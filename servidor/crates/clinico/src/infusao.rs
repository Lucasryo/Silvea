//! Folha de infusão: quem prescreve assina, outra pessoa checa bolsa a bolsa, e só fecha com tudo registrado.
//! Módulo `infusao`. O sistema faz a conta do gotejamento a partir do volume e do tempo que a pessoa escreveu.
//! Não escolhe dose, diluição nem tempo.

use assinatura::{
    Caneta,
    papeis::{self, Papel, Rascunho},
    saude::Documento,
};
use axum::{Json, extract::State, http::StatusCode, response::Response};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use papel::Peca;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{Duration, OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    atendimentos::id_repetido,
    avisos::{self, Alergia, Aviso, Certeza, Ciente, Tipo, Uso, alergias_de, negou_em, usos_de},
    catalogo::Catalogo,
    dentro, eletrolito, leitura,
    pacientes::{Pagina, cursor, le_cursor},
    papel::Partes,
    passado::Passado,
    receitas::Regra,
    resumo::{self, Dono},
    texto::{aceita, palavras},
};

const MODULO: &str = "infusao";
const PAGINA: usize = 30;
/// Troca de uma bolsa para a outra, quando a pessoa não diz outro tempo.
const TROCA: i32 = 5;
/// Gotas por minuto a partir das quais ninguém conta a olho: mais de 3 por segundo.
const GOTAS_DEMAIS: f64 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Via {
    #[default]
    Ev,
    Im,
    Sc,
    Vo,
    /// Pele, olho, nariz, supositório: a observação diz por onde. A tela ainda não oferece, só mostra a que vier.
    Outra,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Item {
    /// A tela cria: é por ele que a checagem acha o item.
    id: Uuid,
    medicamento_id: Option<Uuid>,
    medicamento: String,
    /// Como a pessoa escreveu, com a unidade: "1 g".
    dose: String,
    diluente: String,
    volume_ml: Option<f64>,
    minutos: Option<i32>,
    via: Via,
    /// Só se precisar: fora da conta do horário e não impede de encerrar.
    se_necessario: bool,
    /// Minutos entre a bolsa anterior e esta.
    espera_min: Option<i32>,
    observacao: String,
}

impl Item {
    /// Vinte gotas por mL, o equipo comum. Só na veia e com volume e tempo escritos.
    fn gotas_min(&self) -> Option<f64> {
        self.por_minuto().map(|v| v * 20.0)
    }
    fn ml_h(&self) -> Option<f64> {
        self.por_minuto().map(|v| v * 60.0)
    }
    fn por_minuto(&self) -> Option<f64> {
        let (volume, minutos) = (self.volume_ml?, self.minutos?);
        (self.via == Via::Ev).then(|| volume / f64::from(minutos))
    }
    /// O ritmo como sai no papel. Menos de uma gota por minuto não se conta: vai o número da bomba.
    fn ritmo(&self) -> Option<String> {
        let (g, h) = self.gotas_min().zip(self.ml_h())?;
        Some(match g.round() {
            g if g < 1.0 => format!("{} mL/h", da_bomba(h)).replace('.', ","),
            g => format!("{g} gotas/min"),
        })
    }
    fn completo(&self) -> bool {
        !self.dose.is_empty()
            && match self.via {
                Via::Ev => self.por_minuto().is_some(),
                Via::Outra => !self.observacao.is_empty(),
                Via::Im | Via::Sc | Via::Vo => true,
            }
    }
}

/// Uma casa, ou duas quando é menos de 1 mL por hora: 0,04 não pode virar zero.
fn da_bomba(ml_h: f64) -> f64 {
    let casas = if ml_h < 1.0 { 100.0 } else { 10.0 };
    (ml_h * casas).round() / casas
}

/// Confere as faixas e completa o nome com o catálogo.
fn arruma(itens: &mut [Item], c: &Catalogo) -> Resposta<()> {
    if itens.len() > 30 {
        return Err(Erro::invalido("item_invalido", "A folha tem no máximo 30 itens."));
    }
    let mut ids = std::collections::HashSet::new();
    for (n, i) in itens.iter_mut().enumerate() {
        let recusa =
            |oque: &str| Err(Erro::invalido("item_invalido", format!("Item {}: confira {oque}.", n + 1)));
        if i.id.is_nil() || !ids.insert(i.id) {
            return recusa("o registro, que veio sem id ou repetido");
        }
        if let Some(id) = i.medicamento_id {
            let Some(r) = c.acha(id) else { return recusa("o medicamento") };
            // Comprimido, adesivo e gota não entram em folha de veia, por mais que o nome seja o mesmo.
            if i.via == Via::Ev && !crate::texto::limpa(&r.nome).contains("injetavel") {
                return Err(Erro::invalido(
                    "nao_injetavel",
                    format!("Item {}: {} não é injetável. Escolha a apresentação injetável.", n + 1, r.nome),
                ));
            }
            r.nome.clone_into(&mut i.medicamento);
        }
        for (t, max, oque) in [
            (&mut i.medicamento, 160, "o nome"),
            (&mut i.dose, 60, "a dose"),
            (&mut i.diluente, 120, "o diluente"),
            (&mut i.observacao, 500, "a observação"),
        ] {
            if t.contains('\0') || t.trim().chars().count() > max {
                return recusa(oque);
            }
            *t = t.trim().to_owned();
        }
        if i.medicamento.chars().count() < 2 {
            return recusa("o nome");
        }
        if i.volume_ml.is_some_and(|v| !(v > 0.0 && v <= 5000.0)) {
            return recusa("o volume");
        }
        if i.minutos.is_some_and(|m| !(1..=1440).contains(&m)) {
            return recusa("o tempo");
        }
        if i.espera_min.is_some_and(|m| !(0..=1440).contains(&m)) {
            return recusa("a espera");
        }
    }
    Ok(())
}

/// Uma bolsa depois da outra, na ordem da lista. O que é só se precisar não tem hora.
fn horarios(inicio: Option<OffsetDateTime>, itens: &[Item]) -> Vec<Option<(OffsetDateTime, OffsetDateTime)>> {
    let mut fim: Option<OffsetDateTime> = None;
    itens
        .iter()
        .map(|i| {
            let inicio = inicio.filter(|_| !i.se_necessario)?;
            let comeca = fim.map_or(inicio, |f| f + Duration::minutes(i.espera_min.unwrap_or(TROCA).into()));
            let termina = comeca + Duration::minutes(i.minutos.unwrap_or(0).into());
            fim = Some(termina);
            Some((comeca, termina))
        })
        .collect()
}

/// Outro remédio na observação de um item, ou na orientação. Aqui é sempre pergunta: dois na mesma bolsa se escreve assim.
fn no_texto(itens: &[Item], nomes: &[avisos::Item], orientacao: &str, c: &Catalogo) -> Vec<Aviso> {
    // O que já está na folha não é novidade, nem o que dilui.
    let diluentes: Vec<avisos::Item> =
        itens.iter().map(|i| avisos::Item { nome: i.diluente.clone(), ..avisos::Item::default() }).collect();
    let da_folha: Vec<&avisos::Item> = nomes.iter().chain(&diluentes).collect();
    let citados = |t: &str| dentro::outros_em(t, &da_folha, &[], c);
    let por_item = itens.iter().enumerate().flat_map(|(n, i)| {
        citados(&i.observacao).into_iter().map(move |a| dentro::pergunta(n, &a.nome, Some(&i.medicamento)))
    });
    let no_fim = citados(orientacao).into_iter().map(|a| dentro::pergunta(0, &a.nome, None));
    dentro::sem_repetir(por_item.chain(no_fim))
}

/// Os avisos da receita, mais o do ritmo. Alergia registrada trava igual.
fn da_folha(
    alergias: &[Alergia],
    usos: &[Uso],
    itens: &[Item],
    orientacao: &str,
    regra: &Regra,
) -> Vec<Aviso> {
    let como_receita: Vec<avisos::Item> = itens
        .iter()
        .map(|i| avisos::Item {
            medicamento_id: i.medicamento_id,
            nome: i.medicamento.clone(),
            ..avisos::Item::default()
        })
        .collect();
    let mut l = avisos::avisos_em("folha", alergias, usos, &como_receita, &regra.catalogo, regra.repeticao);
    // O diluente também entra no paciente. Aqui só alergia: soro repetido em toda bolsa é o normal.
    let diluentes: Vec<avisos::Item> =
        itens.iter().map(|i| avisos::Item { nome: i.diluente.clone(), ..avisos::Item::default() }).collect();
    for a in avisos::avisos_em("folha", alergias, &[], &diluentes, &regra.catalogo, false) {
        if !l.iter().any(|x| x.id == a.id) {
            l.push(a);
        }
    }
    for (n, i) in itens.iter().enumerate() {
        if i.gotas_min().is_some_and(|g| g > GOTAS_DEMAIS) {
            l.push(Aviso {
                // Mudou o volume ou o tempo, é outro aviso.
                id: format!("ritmo:{}:{}:{}", i.id, i.volume_ml.unwrap_or(0.0), i.minutos.unwrap_or(0)),
                item: n,
                tipo: Tipo::Ritmo,
                texto: format!(
                    "{}: mais de 3 gotas por segundo. Confira o tempo ou use bomba de infusão.",
                    i.medicamento
                ),
                certeza: Certeza::Alta,
                trava: false,
                geral: false,
                justificativa: None,
            });
        }
    }
    l.extend(perigos(itens, &como_receita, &regra.catalogo));
    if !itens.is_empty() {
        l.extend(avisos::contadas(alergias, &l));
        l.extend(avisos::nao_reconhecidos(alergias, &como_receita, &regra.catalogo));
        l.extend(no_texto(itens, &como_receita, orientacao, &regra.catalogo));
    }
    l
}

/// O máximo de um dia na bula de adulto, em mg. Serve só para achar o erro de digitação: "100 g" no lugar de "1 g". Abaixo
/// dele nada se diz, e nunca se diz qual dose usar. Fontes: bulas do profissional no Bulário da Anvisa. Pede leitura de
/// profissional.
#[rustfmt::skip]
const MAXIMO_DO_DIA: &[(&str, f64)] = &[
    ("ceftriaxona", 4000.0), ("cefazolina", 12_000.0), ("cefepima", 6000.0), ("ceftazidima", 6000.0), ("ampicilina", 14_000.0),
    ("ciprofloxacino", 1200.0), ("levofloxacino", 750.0), ("vancomicina", 4000.0), ("metronidazol", 4000.0),
    ("dipirona", 5000.0), ("paracetamol", 4000.0), ("cetoprofeno", 300.0), ("cetorolaco", 90.0), ("tenoxicam", 40.0),
    ("tramadol", 400.0), ("ondansetrona", 32.0), ("metoclopramida", 30.0), ("omeprazol", 200.0), ("pantoprazol", 160.0),
    ("ferrico", 1000.0), ("ferrica", 1000.0), ("zoledronico", 5.0), ("pamidronato", 90.0),
];
/// O que mata por conta: potássio rápido ou puro, e a dose muitas vezes acima da bula.
fn perigos(itens: &[Item], receita: &[avisos::Item], c: &Catalogo) -> Vec<Aviso> {
    let mut v = vec![];
    let mut avisa = |n: usize, id: String, texto: String, trava: bool| {
        let fim = if trava { "Corrija, ou escreva por que vai manter." } else { "Confira o que escreveu." };
        v.push(Aviso { trava, ..avisos::olhada(id, n, Tipo::Ritmo, format!("{texto} {fim}"), false) });
    };
    for (n, (i, r)) in itens.iter().zip(receita).enumerate() {
        let nome = palavras(&i.medicamento);
        if i.via == Via::Ev {
            // O eletrólito pode estar em qualquer campo: no nome, na dose, no diluente ou na observação.
            // O nome traz a concentração e a dose traz o volume: os dois se leem juntos.
            let campos = [format!("{} {}", i.medicamento, i.dose), i.diluente.clone(), i.observacao.clone()];
            let mut achados: Vec<eletrolito::Achado> = vec![];
            for t in &campos {
                for a in eletrolito::no_texto(t) {
                    if !achados.iter().any(|x| eletrolito::mesmo_sal(x, &a)) {
                        achados.push(a);
                    }
                }
            }
            for a in &achados {
                let (texto, trava) = eletrolito::confere(a, i.volume_ml, i.minutos);
                if trava {
                    // O nome do aviso na tela vem do começo do id: "potassio" só quando é potássio mesmo.
                    let q = if eletrolito::e_potassio(a) { "potassio" } else { "maximo" };
                    avisa(n, format!("{q}:{}:{}", i.id, eletrolito::chave(a)), texto, true);
                }
                if eletrolito::e_potassio(a) && i.diluente.is_empty() {
                    let texto = format!(
                        "{}: potássio na veia nunca vai sem diluir, e aqui falta o diluente.",
                        i.medicamento
                    );
                    avisa(n, format!("potassio:{}:puro", i.id), texto, true);
                }
            }
        }
        let leva = avisos::leva_de(r, c);
        let maximo = MAXIMO_DO_DIA.iter().find(|(m, _)| leva.contains(*m) || nome.iter().any(|w| w == m));
        let dita = avisos::forca(&i.dose);
        if let Some((dita, (_, maior))) = dita.zip(maximo)
            && dita > *maior
        {
            let texto = format!(
                "{}: está escrito {}, e a bula não passa de {maior} mg num dia inteiro.",
                i.medicamento, i.dose
            );
            avisa(n, format!("maximo:{}:{dita}", i.id), texto, dita > maior * 2.0);
        }
        if i.via == Via::Ev && !i.dose.is_empty() {
            // "10 ampolas" não é dose: cada fábrica enche a sua, e sem mg ninguém confere nada.
            let em_ampolas = palavras(&i.dose)
                .iter()
                .any(|w| w.starts_with("ampola") || w.starts_with("amp") || w.starts_with("frasco"));
            if em_ampolas && dita.is_none() {
                let texto = format!(
                    "{}: está escrito {}, e eu não sei quanto vem na ampola. Escreva a dose com a unidade, ou diga por escrito que confere.",
                    i.medicamento, i.dose
                );
                avisa(n, format!("maximo:{}:ampolas", i.id), texto, true);
            } else if maximo.is_none() {
                // Fora da lista de máximos não existe "nenhum aviso": a Silvea diz que não tem com o que comparar.
                let controlado = i
                    .medicamento_id
                    .and_then(|id| c.acha(id))
                    .is_some_and(|r| r.tipo == crate::catalogo::Folha::Controlado);
                let texto = format!(
                    "{}: sem limite conferido para este remédio. Confira a dose na bula{}.",
                    i.medicamento,
                    if controlado { ", e diga por escrito que confere" } else { "" }
                );
                avisa(n, format!("maximo:{}:sem_limite", i.id), texto, controlado);
            }
        }
    }
    v
}

/// Como estão os registros de um item. `corrigida` ficou para trás: vale a que ninguém corrigiu.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Checagem {
    id: Uuid,
    item_id: Uuid,
    tipo: String,
    #[serde(with = "rfc3339")]
    hora: OffsetDateTime,
    motivo: Option<String>,
    corrige: Option<Uuid>,
    correcao: Option<String>,
    por: Option<String>,
    #[serde(with = "rfc3339")]
    registrada_em: OffsetDateTime,
    corrigida: bool,
}

/// Quantos itens ainda pedem registro.
fn faltam(itens: &[Item], checagens: &[Checagem]) -> usize {
    itens.iter().filter(|i| !i.se_necessario && !checagens.iter().any(|c| c.item_id == i.id)).count()
}

/// Registros da folha `i`, do mais antigo ao mais novo.
macro_rules! checagens {
    () => {
        "(select coalesce(jsonb_agg(jsonb_build_object('id', c.id, 'item_id', c.item_id, 'tipo', c.tipo, 'hora', c.hora, \
                 'motivo', c.motivo, 'corrige', c.corrige, 'correcao', c.correcao, 'registrada_em', c.registrada_em, \
                 'por', (select u.nome from usuarios u where u.id = c.usuario_id), \
                 'corrigida', exists (select from checagens k where k.clinica_id = c.clinica_id and k.corrige = c.id)) \
                 order by c.registrada_em, c.id), '[]') \
             from checagens c where c.infusao_id = i.id)"
    };
}

/// Colunas da folha `i`. `$1` é o fuso.
macro_rules! colunas {
    () => {
        concat!(
            "i.id, i.paciente_id, i.profissional_id, i.compromisso_id, i.situacao, i.indicacao, i.orientacao, i.inicio, i.itens, \
             i.avisos_vistos, i.assinada_em, encode(i.resumo_hash, 'hex') as resumo_hash, i.poltrona, i.encerrada_em, \
             i.suspensa_motivo, i.criada_em, i.versao, now() as agora, \
             (select u.nome from usuarios u where u.id = i.encerrada_por) as encerrada_por, \
             jsonb_build_object('id', p.id, 'nome', p.nome, 'nome_social', p.nome_social, 'nascimento', p.nascimento) as paciente, \
             jsonb_build_object('id', f.id, 'nome', f.nome, 'conselho', f.conselho) as profissional, ",
            checagens!(),
            " as checagens, ",
            alergias_de!("i.paciente_id"),
            " as alergias, ",
            negou_em!(),
            " as alergia_negada, case when i.situacao = 'rascunho' then ",
            usos_de!("i.paciente_id"),
            " end as usos, \
             (select jsonb_build_object('id', k.id, 'tipo', k.tipo, 'titulo', k.titulo, 'ordem', k.ordem, \
                 'digital', k.certificado_id is not null, 'codigo', k.codigo, 'emitido_em', k.emitido_em, \
                 'cancelado_em', k.cancelado_em) \
                 from papeis k where k.alvo = 'infusao' and k.alvo_id = i.id order by k.emitido_em desc limit 1) as papel "
        )
    };
}
macro_rules! gente {
    () => {
        " join pacientes p on p.id = i.paciente_id join profissionais f on f.id = i.profissional_id "
    };
}

#[derive(sqlx::FromRow)]
struct Linha {
    id: Uuid,
    paciente_id: Uuid,
    profissional_id: Uuid,
    compromisso_id: Option<Uuid>,
    situacao: String,
    indicacao: String,
    orientacao: String,
    inicio: Option<OffsetDateTime>,
    itens: Jsonb<Vec<Item>>,
    avisos_vistos: Jsonb<Vec<Aviso>>,
    assinada_em: Option<OffsetDateTime>,
    resumo_hash: Option<String>,
    poltrona: Option<i16>,
    encerrada_em: Option<OffsetDateTime>,
    encerrada_por: Option<String>,
    suspensa_motivo: Option<String>,
    criada_em: OffsetDateTime,
    versao: i32,
    agora: OffsetDateTime,
    paciente: Value,
    profissional: Value,
    checagens: Jsonb<Vec<Checagem>>,
    alergias: Option<Jsonb<Vec<Alergia>>>,
    alergia_negada: Option<String>,
    usos: Option<Jsonb<Vec<Uso>>>,
    papel: Option<Jsonb<Papel>>,
    /// Só na gravação do rascunho: a versão nova, quando gravou.
    #[sqlx(default)]
    nova: Option<i32>,
}

impl Linha {
    fn avisos(&self, regra: &Regra) -> Vec<Aviso> {
        let alergias = self.alergias.as_ref().map_or(&[][..], |a| &a.0);
        let usos = self.usos.as_ref().map_or(&[][..], |u| &u.0);
        da_folha(alergias, usos, &self.itens, &self.orientacao, regra)
    }
}

/// O item com a conta feita, como a tela mostra.
#[derive(Serialize)]
struct ItemNaTela {
    #[serde(flatten)]
    item: Item,
    /// Inteiro: ninguém conta meia gota, e menos de uma por minuto fica sem número.
    gotas_min: Option<f64>,
    ml_h: Option<f64>,
    #[serde(with = "rfc3339::option")]
    previsto_em: Option<OffsetDateTime>,
    #[serde(with = "rfc3339::option")]
    termina_em: Option<OffsetDateTime>,
}

fn na_tela(inicio: Option<OffsetDateTime>, itens: Vec<Item>) -> Vec<ItemNaTela> {
    let horas = horarios(inicio, &itens);
    itens
        .into_iter()
        .zip(horas)
        .map(|(item, h)| ItemNaTela {
            gotas_min: item.gotas_min().map(f64::round).filter(|g| *g >= 1.0),
            ml_h: item.ml_h().map(da_bomba),
            previsto_em: h.map(|h| h.0),
            termina_em: h.map(|h| h.1),
            item,
        })
        .collect()
}

#[derive(Serialize)]
pub struct Folha {
    id: Uuid,
    paciente: Value,
    profissional: Value,
    compromisso_id: Option<Uuid>,
    situacao: String,
    indicacao: String,
    orientacao: String,
    #[serde(with = "rfc3339::option")]
    inicio: Option<OffsetDateTime>,
    itens: Vec<ItemNaTela>,
    checagens: Vec<Checagem>,
    faltam: usize,
    avisos: Vec<Aviso>,
    #[serde(with = "rfc3339")]
    criada_em: OffsetDateTime,
    #[serde(with = "rfc3339::option")]
    assinada_em: Option<OffsetDateTime>,
    resumo_hash: Option<String>,
    poltrona: Option<i16>,
    #[serde(with = "rfc3339::option")]
    encerrada_em: Option<OffsetDateTime>,
    encerrada_por: Option<String>,
    suspensa_motivo: Option<String>,
    papel: Option<Papel>,
    /// Só na resposta de assinar: por que saiu para assinar à mão mesmo havendo certificado.
    #[serde(skip_serializing_if = "Option::is_none")]
    aviso_certificado: Option<&'static str>,
    versao: i32,
}

impl Folha {
    /// Rascunho mostra os avisos de agora. Assinada mostra os que foram vistos.
    fn de(l: Linha, regra: Option<&Regra>) -> Self {
        let avisos = match regra {
            Some(r) if l.situacao == "rascunho" => l.avisos(r),
            _ => l.avisos_vistos.0,
        };
        Self {
            papel: l.papel.map(|p| p.0),
            aviso_certificado: None,
            faltam: faltam(&l.itens, &l.checagens),
            itens: na_tela(l.inicio, l.itens.0),
            checagens: l.checagens.0,
            id: l.id,
            paciente: l.paciente,
            profissional: l.profissional,
            compromisso_id: l.compromisso_id,
            situacao: l.situacao,
            indicacao: l.indicacao,
            orientacao: l.orientacao,
            inicio: l.inicio,
            avisos,
            criada_em: l.criada_em,
            assinada_em: l.assinada_em,
            resumo_hash: l.resumo_hash,
            poltrona: l.poltrona,
            encerrada_em: l.encerrada_em,
            encerrada_por: l.encerrada_por,
            suspensa_motivo: l.suspensa_motivo,
            versao: l.versao,
        }
    }
}

async fn busca(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Option<Linha>> {
    Ok(sqlx::query_as::<_, Linha>(concat!(
        "select ",
        colunas!(),
        "from infusoes i",
        gente!(),
        "where i.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?)
}

/// O que a pessoa escreve na folha.
#[derive(Deserialize)]
pub struct Escrita {
    #[serde(default)]
    indicacao: String,
    #[serde(default)]
    orientacao: String,
    #[serde(default, with = "rfc3339::option")]
    inicio: Option<OffsetDateTime>,
    itens: Vec<Item>,
}

impl Escrita {
    fn confere(self, c: &Catalogo) -> Resposta<Self> {
        let mut e = Self {
            indicacao: aceita(self.indicacao, 500)?.trim().to_owned(),
            orientacao: aceita(self.orientacao, 1000)?.trim().to_owned(),
            // O banco guarda microssegundos: cortar aqui faz o repetido comparar igual.
            inicio: self.inicio.map(|q| q.truncate_to_microsecond()),
            itens: self.itens,
        };
        arruma(&mut e.itens, c)?;
        Ok(e)
    }
    fn igual(&self, l: &Linha) -> bool {
        self.indicacao == l.indicacao
            && self.orientacao == l.orientacao
            && self.inicio == l.inicio
            && self.itens == l.itens.0
    }
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    paciente_id: Uuid,
    compromisso_id: Option<Uuid>,
    #[serde(flatten)]
    escrita: Escrita,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Folha>)> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    app.exige_modulo(&s, MODULO).await?;
    let regra = Regra::nova(&app, &s).await?;
    let x = e.escrita.confere(&regra.catalogo)?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let nova = sqlx::query_as::<_, Linha>(concat!(
        "with nova as ( \
             insert into infusoes (clinica_id, id, paciente_id, profissional_id, compromisso_id, indicacao, orientacao, inicio, itens) \
             select $2, $3, p.id, $5, $6, $7, $8, $9, $10 from pacientes p where p.id = $4 and ($6 is null \
                 or exists (select from compromissos c where c.id = $6 and c.paciente_id = p.id)) \
             on conflict do nothing returning *), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $2, $11, $12, 'criou_infusao', 'infusao', nova.id from nova) \
         select ",
        colunas!(),
        "from nova i",
        gente!()
    ))
    .bind(&s.clinica.fuso)
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.paciente_id)
    .bind(profissional)
    .bind(e.compromisso_id)
    .bind(x.indicacao)
    .bind(x.orientacao)
    .bind(x.inicio)
    .bind(Jsonb(&x.itens))
    .bind(novo_id())
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let l = if let Some(l) = nova {
        l
    } else {
        match busca(&mut tx, &s, id).await? {
            Some(l) if l.paciente_id == e.paciente_id && l.profissional_id == profissional => l,
            Some(_) => return Err(id_repetido()),
            None => return Err(Erro::NaoEncontrado),
        }
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Folha::de(l, Some(&regra)))))
}

#[derive(Deserialize)]
pub struct Filtro {
    paciente_id: Uuid,
    #[serde(flatten)]
    pagina: Pagina,
}

#[derive(Serialize, sqlx::FromRow)]
struct Curta {
    id: Uuid,
    situacao: String,
    indicacao: String,
    medicamentos: Value,
    profissional: String,
    #[serde(with = "rfc3339")]
    criada_em: OffsetDateTime,
    #[serde(with = "rfc3339::option")]
    assinada_em: Option<OffsetDateTime>,
    #[serde(with = "rfc3339::option")]
    encerrada_em: Option<OffsetDateTime>,
}

pub async fn lista(State(app): State<App>, Quem(s): Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let (quando, ultimo) = le_cursor(f.pagina.cursor.as_deref())?;
    let leitura = leitura::comeca(&s, f.paciente_id).await;
    let mut tx = app.tx(&s).await?;
    let existe: Option<Option<i32>> = sqlx::query_scalar(
        "select case when $2 then anota_leitura($3, p.id) end from pacientes p where p.id = $1",
    )
    .bind(f.paciente_id)
    .bind(leitura.nova)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    existe.ok_or(Erro::NaoEncontrado)?;
    let mut itens = sqlx::query_as::<_, Curta>(
        "select i.id, i.situacao, i.indicacao, jsonb_path_query_array(i.itens, '$[*].medicamento') as medicamentos, \
             (select f.nome from profissionais f where f.id = i.profissional_id) as profissional, \
             i.criada_em, i.assinada_em, i.encerrada_em \
         from infusoes i where i.paciente_id = $1 and (i.criada_em, i.id) < ($2, $3) \
         order by i.criada_em desc, i.id desc limit 31",
    )
    .bind(f.paciente_id)
    .bind(quando)
    .bind(ultimo)
    .fetch_all(&mut *tx)
    .await?;
    leitura.fecha(tx).await?;
    let tem_mais = itens.len() > PAGINA;
    itens.truncate(PAGINA);
    let proximo = itens.last().filter(|_| tem_mais).map(|u| cursor(u.criada_em, u.id));
    Ok(Json(json!({ "itens": itens, "cursor": proximo })))
}

pub async fn le(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Json<Folha>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let regra = Regra::nova(&app, &s).await?;
    let leitura = leitura::comeca(&s, id).await;
    let mut tx = app.tx(&s).await?;
    let l = sqlx::query_as::<_, Linha>(concat!(
        "select ",
        colunas!(),
        ", case when $3 then anota_leitura($4, i.paciente_id) end as anotou from infusoes i",
        gente!(),
        "where i.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .bind(leitura.nova)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    leitura.fecha(tx).await?;
    Ok(Json(Folha::de(l, Some(&regra))))
}

fn ja_assinada() -> Erro {
    Erro::conflito("assinada", "Esta folha já foi assinada. Para mudar, suspenda e faça outra.")
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    #[serde(flatten)]
    escrita: Escrita,
}

pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Mudanca>,
) -> Resposta<Json<Folha>> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    app.exige_modulo(&s, MODULO).await?;
    let regra = Regra::nova(&app, &s).await?;
    let x = e.escrita.confere(&regra.catalogo)?;
    let mut tx = app.tx(&s).await?;
    // A leitura enxerga a folha como estava antes da gravação: daí saem a versão antiga e o motivo da recusa.
    let mut l = sqlx::query_as::<_, Linha>(concat!(
        "with muda as ( \
             update infusoes set indicacao = $5, orientacao = $6, inicio = $7, itens = $8, versao = versao + 1 \
             where id = $2 and versao = $3 and profissional_id = $4 and situacao = 'rascunho' returning versao) \
         select ",
        colunas!(),
        ", (select versao from muda) as nova from infusoes i",
        gente!(),
        "where i.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .bind(e.versao)
    .bind(profissional)
    .bind(&x.indicacao)
    .bind(&x.orientacao)
    .bind(x.inicio)
    .bind(Jsonb(&x.itens))
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    if l.profissional_id != profissional {
        return Err(Erro::SemAcesso);
    }
    if l.situacao != "rascunho" {
        return Err(ja_assinada());
    }
    if let Some(v) = l.nova {
        l.versao = v;
        (l.indicacao, l.orientacao, l.inicio, l.itens) =
            (x.indicacao, x.orientacao, x.inicio, Jsonb(x.itens));
    } else if l.versao - 1 != e.versao || !x.igual(&l) {
        // Uma versão à frente com a mesma folha é o mesmo envio, repetido por queda de rede.
        return Err(Erro::VersaoAntiga);
    }
    Ok(Json(Folha::de(l, Some(&regra))))
}

#[derive(Deserialize)]
pub struct Assinatura {
    versao: i32,
    pin: String,
    #[serde(default)]
    cientes: Vec<Ciente>,
}

pub async fn assina(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Assinatura>,
) -> Resposta<Json<Folha>> {
    s.exige(Permissao::Prescrever)?;
    s.exige_profissional()?;
    app.exige_modulo(&s, MODULO).await?;
    app.exige_pin(&s, &e.pin).await?;
    let caneta = Caneta::da_pessoa(&app, &s, &e.pin).await?;
    Box::pin(assina_com(&app, &s, id, e.versao, &e.cientes, &caneta)).await.map(Json)
}

/// O que impede de assinar agora, ou os avisos já com a justificativa.
fn confere(
    l: &Linha,
    regra: &Regra,
    passado: &Passado,
    profissional: Uuid,
    versao: i32,
    cientes: &[Ciente],
) -> Resposta<Vec<Aviso>> {
    if l.profissional_id != profissional {
        return Err(Erro::SemAcesso);
    }
    if l.situacao != "rascunho" {
        return Err(ja_assinada());
    }
    if l.versao != versao {
        return Err(Erro::VersaoAntiga);
    }
    if l.itens.is_empty() {
        return Err(Erro::invalido("folha_vazia", "Ponha ao menos um item antes de assinar."));
    }
    if let Some(n) = l.itens.iter().position(|i| !i.completo()) {
        let m = if l.itens[n].via == Via::Outra && !l.itens[n].dose.is_empty() {
            format!("Item {}: escreva por onde na observação.", n + 1)
        } else {
            format!("Item {}: diga a dose e, na veia, o volume e o tempo.", n + 1)
        };
        return Err(Erro::invalido("falta_completar", m));
    }
    let nome =
        l.paciente["nome_social"].as_str().filter(|n| !n.is_empty()).or_else(|| l.paciente["nome"].as_str());
    if let Some(e) =
        passado.trava(nome.and_then(|n| n.split_whitespace().next()).unwrap_or("quem está na ficha"))
    {
        return Err(e);
    }
    let mut vistos = l.avisos(regra);
    avisos::confere(&mut vistos, cientes)?;
    Ok(vistos)
}

/// Como na receita: desenha e assina sem transação aberta, e confere de novo na hora de gravar.
pub async fn assina_com(
    app: &App,
    s: &Sessao,
    id: Uuid,
    versao: i32,
    cientes: &[Ciente],
    caneta: &Caneta,
) -> Resposta<Folha> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    app.exige_modulo(s, MODULO).await?;
    let regra = Regra::nova(app, s).await?;
    let mut tx = app.tx(s).await?;
    let l = busca(&mut tx, s, id).await?.ok_or(Erro::NaoEncontrado)?;
    let outra = nucleo::areas::de_outra(&mut tx, s).await?;
    let passado = Passado::le(&mut tx, s, &regra.catalogo, l.paciente_id, None, &outra).await?;
    confere(&l, &regra, &passado, profissional, versao, cientes)?;
    nucleo::areas::exige_registro(&mut tx, profissional).await?;
    let partes = Partes::busca(&mut tx, app, s, l.paciente_id, profissional).await?;
    tx.commit().await?;
    let quando = partes.casa.agora;
    let folha = Rascunho {
        tipo: "infusao",
        titulo: "Folha de infusão".into(),
        alvo: ("infusao", id),
        ordem: 0,
        clinico: true,
        paciente: Some(partes.doente.papel.nome.clone()),
        emissor: partes.medico.por_escrito(),
        marcas: partes.marcas(Documento::RegistroDeAtendimento),
        peca: no_papel(&l, &partes, caneta.assinatura(quando), false),
    };
    let prontos = papeis::prepara(&partes.casa, caneta, vec![folha]).await?;

    let mut tx = app.tx(s).await?;
    // Trava o paciente antes de reler as alergias, como na receita: a que está sendo registrada agora também vale.
    sqlx::query(
        "select from infusoes i join pacientes p on p.id = i.paciente_id where i.id = $1 for update of p, i",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let l = busca(&mut tx, s, id).await?.ok_or(Erro::NaoEncontrado)?;
    let passado = Passado::le(&mut tx, s, &regra.catalogo, l.paciente_id, None, &outra).await?;
    let vistos = confere(&l, &regra, &passado, profissional, versao, cientes)?;
    let json = |r: Result<Value, serde_json::Error>| r.map_err(|e| Erro::Interno(e.to_string()));
    let (itens, avisos) = (json(serde_json::to_value(&l.itens.0))?, json(serde_json::to_value(&vistos))?);
    let dono = Dono { clinica: s.clinica.id, id, paciente: l.paciente_id, profissional, quando };
    let r = resumo::de_infusao(&dono, (&l.indicacao, &l.orientacao), l.inicio, &itens, &avisos);
    sqlx::query(
        "with assina as ( \
             update infusoes set situacao = 'assinada', avisos_vistos = $4, assinada_em = $5, assinada_por = $3, \
                 resumo_hash = $6, versao = versao + 1 where id = $2 returning versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
             values ($1, $7, $3, 'assinou_infusao', 'infusao', $2, \
                 jsonb_build_object('avisos', $8::int, 'certificado', $9::boolean))) \
         select avisa('infusao', $2, versao) from assina",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(&avisos)
    .bind(quando)
    .bind(r.as_slice())
    .bind(novo_id())
    .bind(i32::try_from(vistos.len()).unwrap_or(i32::MAX))
    .bind(caneta.digital())
    .execute(&mut *tx)
    .await?;
    papeis::grava(&mut tx, s, &prontos).await?;
    let l = busca(&mut tx, s, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Folha { aviso_certificado: caneta.aviso, ..Folha::de(l, None) })
}

/// "1 h 25 min, das 09:30 às 10:55."
fn quanto_dura(horas: &[Option<(String, String)>], minutos: i64, tem_se_precisar: bool) -> Option<String> {
    let correndo: Vec<_> = horas.iter().flatten().collect();
    let (a, b) = correndo.first().zip(correndo.last())?;
    let quanto = match (minutos / 60, minutos % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    };
    let sem = if tem_se_precisar { ", sem o que é só se precisar" } else { "" };
    Some(format!("{quanto}, das {} às {}{sem}.", a.0, b.1))
}

/// O registro do item que ninguém corrigiu.
fn vale(l: &Linha, item: Uuid) -> Option<&Checagem> {
    l.checagens.iter().rfind(|c| c.item_id == item && !c.corrigida)
}

/// `sala` leva o que a enfermagem já registrou. Sem ela, a folha é só a prescrição.
fn no_papel(l: &Linha, partes: &Partes, assinatura: papel::Assinatura, sala: bool) -> Peca {
    let aqui = |t: OffsetDateTime| papel::escrita::em_hora(t.to_offset(partes.casa.agora.offset()).time());
    let previstas = horarios(l.inicio, &l.itens);
    let correndo: Vec<_> = previstas.iter().flatten().collect();
    let minutos = correndo.first().zip(correndo.last()).map_or(0, |(a, b)| (b.1 - a.0).whole_minutes());
    let horas: Vec<_> = previstas.iter().map(|h| h.map(|h| (aqui(h.0), aqui(h.1)))).collect();
    let cheio = |t: &str| (!t.is_empty()).then(|| t.to_owned());
    let item = |(i, h): (&Item, &Option<(String, String)>)| {
        let volume = i.volume_ml.map(|v| format!("{} mL", (v * 10.0).round() / 10.0).replace('.', ","));
        let preparo: Vec<String> =
            [cheio(&i.diluente).map(|d| format!("em {d}")), volume, cheio(&i.observacao)]
                .into_iter()
                .flatten()
                .collect();
        let via = match i.via {
            Via::Ev => "EV",
            Via::Im => "IM",
            Via::Sc => "SC",
            Via::Vo => "VO",
            Via::Outra => "Outra",
        };
        papel::ItemInfusao {
            nome: format!("{}, {}", i.medicamento, i.dose),
            preparo: cheio(&preparo.join(", ")),
            via: i.minutos.map_or_else(|| via.to_owned(), |m| format!("{via}, {m} min")),
            ritmo: i.ritmo(),
            previsto: h.as_ref().map(|h| h.0.clone()),
            feito: vale(l, i.id).filter(|_| sala).map(|c| papel::Feito {
                quando: if c.tipo == "feito" { aqui(c.hora) } else { "não".into() },
                quem: c.por.clone().unwrap_or_default(),
            }),
        }
    };
    let alergia = |a: &Alergia| {
        if a.informada { format!("{} (dita pelo paciente)", a.substancia) } else { a.substancia.clone() }
    };
    let motivo = |(n, i): (usize, &Item)| {
        let m = vale(l, i.id)?.motivo.as_deref()?;
        Some(format!("{}. {}: {m}", n + 1, i.medicamento))
    };
    Peca::Infusao(papel::Infusao {
        numero: None,
        paciente: partes.doente.papel.clone(),
        profissional: partes.medico.papel.clone(),
        alergias: l.alergias.iter().flat_map(|a| &a.0).map(alergia).collect(),
        alergia_negada: l.alergia_negada.clone(),
        indicacao: cheio(&l.indicacao),
        orientacao: cheio(&l.orientacao),
        tempo: quanto_dura(&horas, minutos, l.itens.iter().any(|i| i.se_necessario)),
        itens: l.itens.iter().zip(&horas).map(item).collect(),
        nao_feitos: if sala { l.itens.iter().enumerate().filter_map(motivo).collect() } else { vec![] },
        suspensa: l.suspensa_motivo.clone().filter(|_| sala),
        assinatura,
    })
}

/// `GET /infusoes/{id}/papel`: o que saiu, ou como sairia, com "rascunho" atravessado.
#[derive(Debug, Default, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ViaDoPapel {
    /// O que foi assinado, igual enquanto vale.
    #[default]
    Prescricao,
    /// A mesma folha com as horas e os motivos que a enfermagem registrou até agora.
    Sala,
}

#[derive(Deserialize)]
pub struct QualVia {
    #[serde(default)]
    via: ViaDoPapel,
}

pub async fn papel(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<QualVia>,
) -> Resposta<Response> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    let l = busca(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    sqlx::query("select anota_leitura($1, $2)").bind(s.usuario).bind(l.paciente_id).execute(&mut *tx).await?;
    // Suspensa não sai como foi assinada: vale a via que traz a suspensão escrita.
    let sala = l.situacao == "suspensa" || (q.via == ViaDoPapel::Sala && l.situacao != "rascunho");
    let pronto = if sala { None } else { papeis::bytes(&mut tx, "infusao", id, 0).await? };
    let partes = Partes::busca(&mut tx, &app, &s, l.paciente_id, l.profissional_id).await?;
    tx.commit().await?;
    let peca = || no_papel(&l, &partes, papel::Assinatura::AMao, sala);
    let b = match pronto {
        Some(b) => b,
        None if l.situacao == "rascunho" => partes.casa.rascunho(peca()).await?,
        None => partes.casa.imprime(peca()).await?,
    };
    Ok(papeis::resposta(b, "infusao"))
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Feito {
    Feito,
    NaoFeito,
}

#[derive(Deserialize)]
pub struct NovaChecagem {
    id: Option<Uuid>,
    item_id: Uuid,
    tipo: Feito,
    /// Quando aconteceu. Sem dizer, agora.
    #[serde(default, with = "rfc3339::option")]
    hora: Option<OffsetDateTime>,
    motivo: Option<String>,
    /// O registro errado que esta linha substitui, e o que estava errado nele.
    corrige: Option<Uuid>,
    correcao: Option<String>,
}

fn escrito(t: Option<String>, codigo: &'static str, falta: &str) -> Resposta<String> {
    let t = aceita(t.unwrap_or_default(), 500)?.trim().to_owned();
    if t.chars().count() < 3 { Err(Erro::invalido(codigo, falta)) } else { Ok(t) }
}

/// O banco é quem garante as regras, também contra dois toques ao mesmo tempo. Aqui só vira frase.
fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    match e.regra() {
        Some("duas_pessoas") => {
            Erro::conflito("duas_pessoas", "Quem prescreveu não checa. Peça a outra pessoa da equipe.")
        }
        Some("folha_fechada") => Erro::conflito("folha_fechada", "Esta folha não está aberta para checagem."),
        Some("item_de_outra_folha") => Erro::invalido("item_invalido", "Este item não é desta folha."),
        Some("corrige_daqui") => Erro::invalido("item_invalido", "O registro a corrigir não é deste item."),
        Some("checagem_unica") => Erro::conflito(
            "ja_checado",
            "Este item já tem registro. Se está errado, corrija dizendo o que era.",
        ),
        Some("correcao_unica") => Erro::conflito("ja_corrigido", "Este registro já foi corrigido."),
        Some("poltrona_ocupada") => Erro::conflito("poltrona_ocupada", "Esta poltrona está ocupada."),
        _ => e,
    }
}

pub async fn checa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<NovaChecagem>,
) -> Resposta<(StatusCode, Json<Folha>)> {
    s.exige(Permissao::ChecarInfusao)?;
    app.exige_modulo(&s, MODULO).await?;
    let agora = OffsetDateTime::now_utc();
    let hora = e.hora.unwrap_or(agora).truncate_to_microsecond();
    // Relógio de tablet adianta. Até dois minutos vale a hora daqui, para não travar quem está à beira da poltrona.
    if hora > agora + Duration::minutes(2) {
        return Err(Erro::invalido("hora_futura", "A hora ainda não chegou."));
    }
    let hora = hora.min(agora.truncate_to_microsecond());
    if hora < agora - Duration::hours(24) {
        return Err(Erro::invalido("hora_antiga", "A hora passou de um dia atrás. Confira."));
    }
    let (tipo, motivo) = match e.tipo {
        // O porquê de um feito só conta quando ele veio antes da assinatura: a ordem foi dita de boca.
        Feito::Feito => ("feito", e.motivo),
        Feito::NaoFeito => {
            ("nao_feito", Some(escrito(e.motivo, "falta_motivo", "Diga por que não foi feito.")?))
        }
    };
    let correcao = match e.corrige {
        Some(_) => {
            Some(escrito(e.correcao, "falta_motivo", "Diga o que estava errado no registro anterior.")?)
        }
        None => None,
    };
    let checagem = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // No minuto: a hora se escreve sem segundos.
    let antes = tipo == "feito"
        && sqlx::query_scalar::<_, bool>(
            "select coalesce($2 < date_trunc('minute', i.assinada_em), false) from infusoes i where i.id = $1",
        )
        .bind(id)
        .bind(hora)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or(false);
    let motivo = match (tipo, antes) {
        ("feito", true) => Some(escrito(
            motivo,
            "antes_da_prescricao",
            "A hora é antes da prescrição assinada. Confira, ou diga por que foi dado antes dela.",
        )?),
        ("feito", false) => None,
        _ => motivo,
    };
    // Motivo fica no registro, não no histórico geral: pode ter dado de saúde.
    let entrou: bool = sqlx::query_scalar(
        "with c as ( \
             insert into checagens (clinica_id, id, infusao_id, item_id, tipo, hora, motivo, corrige, correcao, usuario_id) \
             select $1, $2, i.id, $4, $5, $6, $7, $8, $9, $10 from infusoes i where i.id = $3 \
             on conflict (clinica_id, id) do nothing returning id), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $11, $10, case when $8 is null then 'checou_infusao' else 'corrigiu_checagem' end, 'infusao', $3 from c) \
         select exists (select from c)",
    )
    .bind(s.clinica.id)
    .bind(checagem)
    .bind(id)
    .bind(e.item_id)
    .bind(tipo)
    .bind(hora)
    .bind(&motivo)
    .bind(e.corrige)
    .bind(correcao)
    .bind(s.usuario)
    .bind(novo_id())
    .fetch_one(&mut *tx)
    .await
    .map_err(traduz)?;
    let l = busca(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if entrou {
        nucleo::eventos::publica(&mut tx, s.clinica.id, "infusao", id, l.versao).await?;
    } else if !l.checagens.iter().any(|c| c.id == checagem && c.item_id == e.item_id && c.tipo == tipo) {
        return Err(id_repetido());
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Folha::de(l, None))))
}

#[derive(Deserialize)]
pub struct Lugar {
    versao: i32,
    poltrona: Option<i16>,
}

pub async fn poltrona(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Lugar>,
) -> Resposta<Json<Folha>> {
    s.exige(Permissao::ChecarInfusao)?;
    app.exige_modulo(&s, MODULO).await?;
    if e.poltrona.is_some_and(|p| !(1..=200).contains(&p)) {
        return Err(Erro::invalido("pedido_invalido", "Esta poltrona não existe."));
    }
    anda(
        &app,
        &s,
        id,
        sqlx::query_scalar(
            "with muda as ( \
                 update infusoes set poltrona = $3, versao = versao + 1 \
                 where id = $1 and versao = $2 and situacao in ('assinada', 'em_curso') returning versao) \
             select avisa('infusao', $1, versao) from muda, lateral nomeia_passo('mudou_a_poltrona', 'infusao', $1)",
        )
        .bind(id)
        .bind(e.versao)
        .bind(e.poltrona),
    )
    .await
}

type Passo<'q> = sqlx::query::QueryScalar<'q, sqlx::Postgres, i32, sqlx::postgres::PgArguments>;

/// Roda um passo da folha aberta e devolve como ela ficou. O passo não achou a linha: diz por quê.
async fn anda(app: &App, s: &Sessao, id: Uuid, passo: Passo<'_>) -> Resposta<Json<Folha>> {
    let mut tx = app.tx(s).await?;
    let andou = passo.fetch_optional(&mut *tx).await.map_err(traduz)?;
    let l = busca(&mut tx, s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if andou.is_none() {
        return Err(match l.situacao.as_str() {
            "rascunho" => Erro::conflito("nao_assinada", "Esta folha ainda é rascunho."),
            "encerrada" | "suspensa" => Erro::conflito("folha_fechada", "Esta folha já foi fechada."),
            _ => Erro::VersaoAntiga,
        });
    }
    tx.commit().await?;
    Ok(Json(Folha::de(l, None)))
}

#[derive(Deserialize)]
pub struct Fim {
    versao: i32,
    pin: String,
}

pub async fn encerra(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Fim>,
) -> Resposta<Json<Folha>> {
    s.exige(Permissao::ChecarInfusao)?;
    app.exige_modulo(&s, MODULO).await?;
    app.exige_pin(&s, &e.pin).await?;
    let mut tx = app.tx(&s).await?;
    // Trava antes de contar: checagem que está entrando termina primeiro, e a próxima já encontra fechada.
    sqlx::query("select from infusoes where id = $1 for update").bind(id).execute(&mut *tx).await?;
    let mut l = busca(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    match l.situacao.as_str() {
        "rascunho" => return Err(Erro::conflito("nao_assinada", "Esta folha ainda é rascunho.")),
        "encerrada" | "suspensa" => {
            return Err(Erro::conflito("folha_fechada", "Esta folha já foi fechada."));
        }
        _ => {}
    }
    match faltam(&l.itens, &l.checagens) {
        0 => {}
        n => {
            let m =
                if n == 1 { "Falta registrar 1 item.".into() } else { format!("Falta registrar {n} itens.") };
            return Err(Erro::conflito("falta_checar", m));
        }
    }
    if l.versao != e.versao {
        return Err(Erro::VersaoAntiga);
    }
    let (versao, _): (i32, i32) = sqlx::query_as(
        "with fim as ( \
             update infusoes set situacao = 'encerrada', encerrada_em = now(), encerrada_por = $3, versao = versao + 1 \
             where id = $2 returning versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             values ($1, $4, $3, 'encerrou_infusao', 'infusao', $2)) \
         select versao, avisa('infusao', $2, versao) from fim",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(novo_id())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    (l.situacao, l.versao) = ("encerrada".into(), versao);
    (l.encerrada_em, l.encerrada_por) = (Some(l.agora), Some(s.nome.clone()));
    Ok(Json(Folha::de(l, None)))
}

#[derive(Deserialize)]
pub struct Suspensao {
    versao: i32,
    pin: String,
    motivo: String,
}

/// Só quem prescreve. O que já foi checado fica como está, e o resto não corre mais.
pub async fn suspende(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Suspensao>,
) -> Resposta<Json<Folha>> {
    s.exige(Permissao::Prescrever)?;
    s.exige_profissional()?;
    app.exige_modulo(&s, MODULO).await?;
    let motivo = escrito(Some(e.motivo), "falta_motivo", "Diga por que está suspendendo.")?;
    app.exige_pin(&s, &e.pin).await?;
    anda(
        &app,
        &s,
        id,
        sqlx::query_scalar(
            "with fim as ( \
                 update infusoes set situacao = 'suspensa', encerrada_em = now(), encerrada_por = $4, suspensa_motivo = $5, \
                     versao = versao + 1 \
                 where id = $2 and versao = $3 and situacao in ('assinada', 'em_curso') returning versao), \
             papel as ( \
                 update papeis k set cancelado_em = now() from fim \
                 where k.alvo = 'infusao' and k.alvo_id = $2 and k.cancelado_em is null), \
             hist as ( \
                 insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
                 select $1, $6, $4, 'suspendeu_infusao', 'infusao', $2 from fim) \
             select avisa('infusao', $2, versao) from fim",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(e.versao)
        .bind(s.usuario)
        .bind(motivo)
        .bind(novo_id()),
    )
    .await
}

#[derive(sqlx::FromRow)]
struct NaSala {
    id: Uuid,
    situacao: String,
    poltrona: Option<i16>,
    inicio: Option<OffsetDateTime>,
    assinada_em: Option<OffsetDateTime>,
    itens: Jsonb<Vec<Item>>,
    checagens: Jsonb<Vec<Checagem>>,
    paciente: Value,
    alergias: Option<Value>,
    profissional: String,
    versao: i32,
}

/// Todas as folhas assinadas que ainda não fecharam, também a esquecida de ontem: alguém precisa ver.
pub async fn sala(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    app.exige_modulo(&s, MODULO).await?;
    let mut tx = app.tx(&s).await?;
    // A anotação vai sempre: quem senta na poltrona no meio da hora também precisa entrar no histórico. Repetida,
    // ela não grava nada.
    let folhas = sqlx::query_as::<_, NaSala>(concat!(
        "select i.id, i.situacao, i.poltrona, i.inicio, i.assinada_em, i.itens, i.versao, ",
        checagens!(),
        " as checagens, ",
        alergias_de!("i.paciente_id"),
        " as alergias, \
             (select jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome), 'nascimento', p.nascimento) \
                 from pacientes p where p.id = i.paciente_id) as paciente, \
             (select coalesce(f.curto, f.nome) from profissionais f where f.id = i.profissional_id) as profissional, \
             anota_leitura($1, i.paciente_id) as anotou \
         from (select * from infusoes x where x.situacao in ('assinada', 'em_curso') order by x.assinada_em, x.id limit 100) i \
         order by i.assinada_em, i.id"
    ))
    .bind(s.usuario)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let itens: Vec<Value> = folhas
        .into_iter()
        .map(|l| {
            let faltam = faltam(&l.itens, &l.checagens);
            let itens = na_tela(l.inicio, l.itens.0);
            let hora = |q: Option<OffsetDateTime>| {
                q.and_then(|q| q.format(&time::format_description::well_known::Rfc3339).ok())
            };
            json!({
                "id": l.id, "situacao": l.situacao, "poltrona": l.poltrona, "paciente": l.paciente,
                "alergias": l.alergias.unwrap_or_else(|| json!([])), "profissional": l.profissional,
                "inicio": hora(l.inicio), "assinada_em": hora(l.assinada_em),
                "termina_em": hora(itens.iter().filter_map(|i| i.termina_em).max()),
                "faltam": faltam, "itens": itens, "checagens": l.checagens.0, "versao": l.versao,
            })
        })
        .collect();
    Ok(Json(json!({ "itens": itens })))
}

#[cfg(test)]
mod testes {
    use super::*;

    fn item(n: u128, volume: f64, minutos: i32) -> Item {
        Item {
            id: Uuid::from_u128(n),
            medicamento: "Dipirona".into(),
            dose: "1 g".into(),
            volume_ml: Some(volume),
            minutos: Some(minutos),
            ..Item::default()
        }
    }

    #[test]
    fn conta_do_gotejamento() {
        let i = item(1, 100.0, 30);
        let t = &na_tela(None, vec![i.clone()])[0];
        assert_eq!((t.gotas_min, t.ml_h, t.previsto_em), (Some(67.0), Some(200.0), None));
        assert_eq!(i.ritmo().as_deref(), Some("67 gotas/min"));
        let na_boca = Item { via: Via::Vo, ..i };
        assert_eq!((na_boca.gotas_min(), na_boca.completo()), (None, true));
        // 5 mL em um dia: "0 gotas/min" no papel seria o soro parado.
        let lento = item(1, 5.0, 1440);
        assert_eq!(lento.ritmo().as_deref(), Some("0,21 mL/h"));
        let t = &na_tela(None, vec![lento])[0];
        assert_eq!((t.gotas_min, t.ml_h), (None, Some(0.21)));
        assert!(!Item { minutos: None, ..item(1, 100.0, 1) }.completo());
        assert!(!Item { dose: String::new(), ..item(1, 100.0, 30) }.completo());
    }

    #[test]
    fn uma_bolsa_depois_da_outra() {
        let q = OffsetDateTime::UNIX_EPOCH;
        let l = [
            item(1, 100.0, 30),
            Item { se_necessario: true, ..item(2, 100.0, 60) },
            item(3, 100.0, 20),
            Item { espera_min: Some(0), ..item(4, 50.0, 10) },
        ];
        let m = |x: Option<(OffsetDateTime, OffsetDateTime)>| {
            x.map(|(a, b)| ((a - q).whole_minutes(), (b - q).whole_minutes()))
        };
        let h: Vec<_> = horarios(Some(q), &l).into_iter().map(m).collect();
        assert_eq!(h, [Some((0, 30)), None, Some((35, 55)), Some((55, 65))]);
        assert!(horarios(None, &l).iter().all(Option::is_none));
    }

    #[test]
    fn ritmo_avisa_e_nao_trava() {
        let regra = Regra { catalogo: std::sync::Arc::default(), repeticao: true };
        let l = da_folha(&[], &[], &[item(1, 500.0, 50), item(2, 500.0, 49)], "", &regra);
        let ritmo: Vec<_> = l.iter().filter(|a| a.tipo == Tipo::Ritmo).collect();
        assert_eq!(
            (ritmo.len(), ritmo[0].item, ritmo[0].trava),
            (1, 1, false),
            "200 em ponto ainda se conta"
        );
        assert!(l.iter().any(|a| a.texto.ends_with("aparece duas vezes nesta folha.")));
    }

    #[test]
    fn potassio_rapido_dose_de_cem_gramas_e_ferro_em_quem_reagiu_seguram() {
        let regra = Regra { catalogo: std::sync::Arc::new(avisos::testes::de_verdade()), repeticao: true };
        let trava = |alergia: &str, i: Item| {
            let a = Alergia { id: Uuid::from_u128(9), substancia: alergia.into(), informada: false };
            let l = da_folha(
                if alergia.is_empty() { &[] } else { std::slice::from_ref(&a) },
                &[],
                &[i],
                "",
                &regra,
            );
            l.iter().any(|a| a.trava)
        };
        let i = |nome: &str, dose: &str, diluente: &str, minutos: i32| Item {
            medicamento: nome.into(),
            dose: dose.into(),
            diluente: diluente.into(),
            ..item(1, 100.0, minutos)
        };
        let soro = "Soro fisiológico 0,9%";
        assert!(trava("", i("Cloreto de potássio 19,1%", "10 ml", soro, 1)));
        assert!(trava("", i("KCl 19,1%", "10 ml", "", 120)));
        // Dez mL de 19,1% em 100 mL de soro são 256 mEq por litro: devagar não conserta a concentração.
        assert!(trava("", i("Cloreto de potássio 19,1%", "10 ml", soro, 240)));
        assert!(!trava("", i("Cloreto de potássio 19,1%", "1 ml", soro, 240)));
        assert!(trava("", i("Ceftriaxona", "100 g", soro, 30)));
        assert!(!trava("", i("Ceftriaxona", "2 g", soro, 30)));
        assert!(trava("ferro", i("Noripurum", "100 mg", soro, 30)));
        assert!(trava("Noripurum", i("Sacarato de hidróxido férrico", "100 mg", soro, 30)));
        assert!(!trava("", i("Noripurum", "200 mg", soro, 30)));
    }

    #[test]
    fn alergia_vale_para_o_diluente_e_a_informada_nao_trava() {
        let regra = Regra { catalogo: std::sync::Arc::default(), repeticao: true };
        let a = |s: &str, informada| Alergia { id: Uuid::from_u128(9), substancia: s.into(), informada };
        let i = Item { diluente: "Lidocaína 1%".into(), ..item(1, 100.0, 30) };
        let l = da_folha(&[a("lidocaina", false)], &[], &[i], "", &regra);
        assert_eq!((l.len(), l[0].tipo, l[0].trava), (1, Tipo::Alergia, true));
        let l = da_folha(&[a("dipirona", true)], &[], &[item(1, 100.0, 30)], "", &regra);
        assert_eq!((l[0].trava, l[0].certeza), (false, Certeza::Media));
        assert!(l[0].texto.contains("sem conferir"), "{}", l[0].texto);
    }
}
