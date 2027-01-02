//! Receita: rascunho com avisos, assinatura com PIN e cancelamento com motivo.

use std::sync::Arc;

use assinatura::{
    Caneta,
    papeis::{self, Papel},
};
use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, areas,
    banco::Tx,
    erro::{Busca, Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use time::{Date, OffsetDateTime, serde::rfc3339};
use uuid::Uuid;

use crate::{
    atendimentos::id_repetido,
    avisos::{self, Alergia, Aviso, Ciente, Item, Uso, alergias_de, usos_de},
    catalogo::{self, Catalogo},
    cobre, cuidado, dentro,
    jeito::{self, Falta},
    leitura, marcas,
    papel::{self, FolhaDaReceita, Partes, Quando},
    passado::Passado,
    relido::{self, Escrito, Relido, Sabido, escrito},
    resumo::{self, Dono},
    texto::aceita,
    trechos,
};

/// Colunas da receita `r`, com o que a regra dos avisos precisa quando ainda é rascunho. `$1` é o fuso.
macro_rules! colunas {
    () => {
        concat!(
            "r.id, r.paciente_id, r.profissional_id, r.atendimento_id, r.situacao, r.cuidado, r.itens, r.avisos_vistos, r.criada_em, \
         r.assinada_em, encode(r.resumo_hash, 'hex') as resumo_hash, r.cancelada_em, r.cancelada_motivo, r.versao, \
         jsonb_build_object('id', p.id, 'nome', p.nome, 'nome_social', p.nome_social, 'nascimento', p.nascimento) as paciente, \
         jsonb_build_object('id', f.id, 'nome', f.nome, 'conselho', f.conselho) as profissional, \
         case when r.situacao = 'rascunho' then ",
            alergias_de!("r.paciente_id"),
            " end as alergias, case when r.situacao = 'rascunho' then ",
            usos_de!("r.paciente_id"),
            " end as usos, case when r.situacao = 'rascunho' and not r.cuidado then (select ",
            escrito!("and o.id <> r.id"),
            " from atendimentos t where t.id = r.atendimento_id and t.enganado_em is null) end as escrito, (select coalesce(jsonb_object_agg(j.chave, j.valor), '{}') from ajustes j \
                 where j.chave like 'receita%') as ajustes, \
             (coalesce(r.assinada_em, now()) at time zone $1)::date as dia, \
             (select n.especie from animais n where n.paciente_id = r.paciente_id) as especie, \
             exists (select from atendimentos t where t.id = r.atendimento_id and t.enganado_em is not null) as enganado, \
             (select coalesce(jsonb_agg(jsonb_build_object('id', k.id, 'tipo', k.tipo, 'titulo', k.titulo, 'ordem', k.ordem, \
                 'digital', k.certificado_id is not null, 'codigo', k.codigo, 'emitido_em', k.emitido_em, \
                 'cancelado_em', k.cancelado_em) order by k.ordem), '[]') \
                 from papeis k where k.alvo = 'receita' and k.alvo_id = r.id) as papeis "
        )
    };
}
macro_rules! gente {
    () => {
        " join pacientes p on p.id = r.paciente_id join profissionais f on f.id = r.profissional_id "
    };
}

#[derive(sqlx::FromRow)]
struct Linha {
    id: Uuid,
    paciente_id: Uuid,
    profissional_id: Uuid,
    atendimento_id: Option<Uuid>,
    situacao: String,
    cuidado: bool,
    itens: Jsonb<Vec<Item>>,
    avisos_vistos: Jsonb<Vec<Aviso>>,
    criada_em: OffsetDateTime,
    assinada_em: Option<OffsetDateTime>,
    resumo_hash: Option<String>,
    cancelada_em: Option<OffsetDateTime>,
    cancelada_motivo: Option<String>,
    versao: i32,
    paciente: Value,
    profissional: Value,
    alergias: Option<Jsonb<Vec<Alergia>>>,
    usos: Option<Jsonb<Vec<Uso>>>,
    /// Só no rascunho: a evolução de onde ela saiu, para reler.
    escrito: Option<Jsonb<Escrito>>,
    /// Vias e validade, no que a clínica mudou.
    ajustes: Value,
    papeis: Jsonb<Vec<Papel>>,
    /// O da assinatura, ou hoje.
    dia: Date,
    /// Só quando o paciente é animal.
    especie: Option<String>,
    /// O atendimento dela foi marcado como escrito no paciente errado.
    enganado: bool,
    /// Só na gravação do rascunho: a versão nova, quando gravou.
    #[sqlx(default)]
    nova: Option<i32>,
}

#[derive(Serialize)]
pub struct Receita {
    id: Uuid,
    paciente: Value,
    profissional: Value,
    atendimento_id: Option<Uuid>,
    situacao: String,
    /// Prescrição de cuidado, sem remédio: a da psicologia.
    cuidado: bool,
    itens: Vec<Item>,
    avisos: Vec<Aviso>,
    #[serde(with = "rfc3339")]
    criada_em: OffsetDateTime,
    #[serde(with = "rfc3339::option")]
    assinada_em: Option<OffsetDateTime>,
    resumo_hash: Option<String>,
    #[serde(with = "rfc3339::option")]
    cancelada_em: Option<OffsetDateTime>,
    cancelada_motivo: Option<String>,
    /// Uma receita misturada sai em mais de uma folha.
    folhas: Vec<FolhaDaReceita>,
    /// Só no rascunho: itens de nome desconhecido, em que a tela pergunta o tipo antes de assinar.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    falta_tipo: Vec<usize>,
    /// Só no rascunho: o que falta em cada item para assinar.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    faltas: Vec<Falta>,
    /// Só no rascunho: itens de nome que nem o catálogo nem o registro de marcas conhecem.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    desconhecidos: Vec<usize>,
    /// Só no rascunho: itens cuja frase mudou ou sumiu da evolução.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    soltos: Vec<usize>,
    /// Só no rascunho: itens em que o papel diz outra coisa que o pedaço do texto de onde vieram. A janela do PIN mostra os dois.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    diferem: Vec<usize>,
    /// Só na resposta de assinar: por que saiu para assinar à mão mesmo havendo certificado.
    #[serde(skip_serializing_if = "Option::is_none")]
    aviso_certificado: Option<&'static str>,
    versao: i32,
}

/// O que a regra dos avisos precisa além da receita. A folha de infusão usa a mesma.
pub struct Regra {
    pub catalogo: Arc<Catalogo>,
    pub repeticao: bool,
}

impl Regra {
    pub async fn nova(app: &App, s: &Sessao) -> Resposta<Self> {
        Ok(Self {
            repeticao: app.modulo_ligado(s, "alergia_interacao").await?,
            catalogo: catalogo::do_banco(app, s).await?,
        })
    }
    /// O que o texto da consulta diz e a receita ou a ficha não.
    fn relido(&self, l: &Linha) -> Relido {
        let Some(e) = l.escrito.as_ref().filter(|_| !l.itens.is_empty()) else { return Relido::default() };
        let receitas: Vec<Item> = l.itens.iter().chain(&e.itens).cloned().collect();
        let sabido = Sabido {
            receitas: &receitas,
            usos: l.usos.as_ref().map_or(&[][..], |u| &u.0),
            alergias: l.alergias.as_ref().map_or(&[][..], |a| &a.0),
            de_outro: &e.de_outro,
        };
        relido::rele(&e.texto, &sabido, &self.catalogo)
    }
    fn avisos(&self, l: &Linha) -> Vec<Aviso> {
        if l.cuidado {
            return vec![];
        }
        let alergias = l.alergias.as_ref().map_or(&[][..], |a| &a.0);
        let usos = l.usos.as_ref().map_or(&[][..], |u| &u.0);
        let mut lista = avisos::avisos(alergias, usos, &l.itens, &self.catalogo, self.repeticao);
        lista.extend(avisos::da_especie(l.especie.as_deref(), &l.itens, &self.catalogo));
        // Receita vazia ainda não tem o que conferir.
        if !l.itens.is_empty() {
            lista.extend(avisos::contadas(alergias, &lista));
            lista.extend(avisos::nao_reconhecidos(alergias, &l.itens, &self.catalogo));
            lista.extend(avisos::posologia(&l.itens, &self.catalogo));
            lista.extend(dentro::duvidas(&l.itens, &self.catalogo));
        }
        lista
    }
    /// Posições dos itens em que a pessoa ainda precisa dizer o tipo.
    fn falta_tipo(&self, l: &Linha) -> Vec<usize> {
        let falta = |(n, i): (usize, &Item)| i.falta_tipo(&self.catalogo).then_some(n);
        if l.cuidado { vec![] } else { l.itens.iter().enumerate().filter_map(falta).collect() }
    }
    fn faltas(&self, itens: &[Item]) -> Vec<Falta> {
        itens
            .iter()
            .enumerate()
            .filter_map(|(n, i)| jeito::falta(n, i, i.falta_tipo(&self.catalogo)))
            .collect()
    }
    fn desconhecidos(&self, itens: &[Item]) -> Vec<usize> {
        let nao = |i: &Item| i.medicamento_id.is_none() && !marcas::sabe(&i.nome, &self.catalogo).conhecido;
        itens.iter().enumerate().filter(|(_, i)| nao(i)).map(|(n, _)| n).collect()
    }
}

impl Linha {
    /// O que os outros textos da pessoa dizem de alergia. Prescrição de cuidado não leva remédio.
    async fn passado(
        &self,
        tx: &mut Tx,
        s: &Sessao,
        regra: &Regra,
        outra: &areas::DeOutra,
    ) -> Resposta<Passado> {
        if self.cuidado {
            return Ok(Passado::default());
        }
        Passado::le(tx, s, &regra.catalogo, self.paciente_id, self.atendimento_id, outra).await
    }
    /// Nenhum pedaço do texto da consulta que fala de remédio está sem resposta.
    async fn responde_ao_texto(&self, tx: &mut Tx, regra: &Regra) -> Resposta<()> {
        match self.atendimento_id.filter(|_| !self.cuidado) {
            Some(t) => trechos::confere(tx, t, &regra.catalogo).await,
            None => Ok(()),
        }
    }
    /// Rascunho de antes ganha o jeito dele ao ser lido: a tela e o papel saem da mesma frase.
    fn assentada(mut self) -> Self {
        if self.situacao == "rascunho" && !self.cuidado {
            self.itens.iter_mut().filter(|i| i.jeito.is_none()).for_each(jeito::assenta);
        }
        self
    }
    fn soltos(&self) -> Vec<usize> {
        self.escrito.as_ref().map_or_else(Vec::new, |e| jeito::soltos(&self.itens, &e.texto))
    }
}

impl Receita {
    /// Rascunho mostra os avisos de agora. Assinada mostra os que foram vistos.
    fn de(l: Linha, regra: Option<&Regra>) -> Self {
        let mut l = l.assentada();
        let soltos = l.soltos();
        let (faltas, desconhecidos) = match regra {
            Some(r) if l.situacao == "rascunho" && !l.cuidado => {
                (r.faltas(&l.itens), r.desconhecidos(&l.itens))
            }
            _ => (vec![], vec![]),
        };
        let (avisos, falta_tipo) = match regra {
            Some(r) if l.situacao == "rascunho" => (r.avisos(&l), r.falta_tipo(&l)),
            _ => (l.avisos_vistos.0, vec![]),
        };
        let mut diferem = vec![];
        if !l.cuidado {
            if l.situacao == "rascunho" {
                diferem = (0..l.itens.len()).filter(|n| cobre::difere(&l.itens[*n])).collect();
            }
            papel::frases(&mut l.itens);
        }
        Self {
            diferem,
            faltas,
            desconhecidos,
            soltos,
            folhas: papel::na_tela(
                &l.itens,
                l.cuidado,
                &l.ajustes,
                &l.papeis,
                l.situacao == "rascunho",
                Quando { dia: l.dia, animal: l.especie.is_some() },
            ),
            falta_tipo,
            aviso_certificado: None,
            id: l.id,
            paciente: l.paciente,
            profissional: l.profissional,
            atendimento_id: l.atendimento_id,
            situacao: l.situacao,
            cuidado: l.cuidado,
            itens: l.itens.0,
            avisos,
            criada_em: l.criada_em,
            assinada_em: l.assinada_em,
            resumo_hash: l.resumo_hash,
            cancelada_em: l.cancelada_em,
            cancelada_motivo: l.cancelada_motivo,
            versao: l.versao,
        }
    }
}

impl Receita {
    /// Alguma folha só vale no papel, com a assinatura à mão, mesmo com certificado. Talonário não conta: já era assim.
    pub(crate) fn sai_em_papel(&self) -> bool {
        self.folhas.iter().any(|f| f.papel.is_some() && f.farmacia.as_ref().is_some_and(|x| !x.eletronica))
    }
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    paciente_id: Uuid,
    atendimento_id: Option<Uuid>,
    itens: Vec<Item>,
}

#[derive(Deserialize)]
pub struct Itens {
    itens: Vec<Item>,
}

/// `POST /receitas/como-sai`: os itens como o papel os levaria, com a frase de cada um e o que falta. Não grava nada: a
/// tela pergunta aqui em vez de montar a frase dela.
pub async fn como_sai(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut e): Corpo<Itens>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::Prescrever)?;
    let regra = Regra::nova(&app, &s).await?;
    avisos::arruma(&mut e.itens, &regra.catalogo)?;
    let (faltas, desconhecidos) = (regra.faltas(&e.itens), regra.desconhecidos(&e.itens));
    Ok(Json(json!({ "itens": e.itens, "faltas": faltas, "desconhecidos": desconhecidos })))
}

/// O que esta pessoa prescreve: `false` é remédio, `true` é cuidado. Quem não prescreve nenhum dos dois não abre nova nem
/// assina a que ficou. Ler e cancelar a antiga continuam valendo.
pub(crate) async fn prescreve_cuidado(tx: &mut Tx, profissional: Uuid) -> Resposta<bool> {
    let (area, conselho): (Option<String>, Option<String>) = sqlx::query_as(
        "select p.area, coalesce(f.conselho, p.conselho) from profissionais p \
         left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
         where p.id = $1",
    )
    .bind(profissional)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::SemAcesso)?;
    let casa = areas::da_casa(tx).await?;
    let dela = areas::da_pessoa(area.as_deref(), conselho.as_deref(), &casa);
    if areas::RECEITAM.contains(&dela.id) {
        return Ok(false);
    }
    if areas::PRESCREVEM_CUIDADO.contains(&dela.id) {
        return Ok(true);
    }
    Err(nao_receita(dela.nome))
}

pub(crate) fn nao_receita(area: &str) -> Erro {
    Erro::conflito("nao_receita", format!("{area} não usa receita de remédio."))
}

fn arruma(itens: &mut [Item], cuidado: bool, regra: &Regra) -> Resposta<()> {
    if cuidado { cuidado::arruma(itens, &regra.catalogo) } else { avisos::arruma(itens, &regra.catalogo) }
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut e): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Receita>)> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let regra = Regra::nova(&app, &s).await?;
    let id = e.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    let cuidado = prescreve_cuidado(&mut tx, profissional).await?;
    arruma(&mut e.itens, cuidado, &regra)?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let nova = sqlx::query_as::<_, Linha>(concat!(
        "with nova as ( \
             insert into receitas (clinica_id, id, paciente_id, profissional_id, atendimento_id, itens, cuidado) \
             select $2, $3, p.id, $5, $6, $7, $10 from pacientes p where p.id = $4 and ($6 is null \
                 or exists (select from atendimentos a where a.id = $6 and a.paciente_id = p.id \
                     and (a.profissional_id = any($11)) is not true)) \
             on conflict do nothing returning *), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $2, $8, $9, 'criou_receita', 'receita', nova.id from nova) \
         select ",
        colunas!(),
        "from nova r",
        gente!()
    ))
    .bind(&s.clinica.fuso)
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.paciente_id)
    .bind(profissional)
    .bind(e.atendimento_id)
    .bind(Jsonb(&e.itens))
    .bind(novo_id())
    .bind(s.usuario)
    .bind(cuidado)
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?;
    let l = if let Some(l) = nova {
        l
    } else {
        // O mesmo pedido de novo, ou um id que não é daqui.
        let antiga = busca(&mut tx, &s, id).await?;
        match antiga {
            Some(l) if l.paciente_id == e.paciente_id && l.profissional_id == profissional => l,
            Some(_) => return Err(id_repetido()),
            // Paciente de outra clínica, ou atendimento que não é deste paciente.
            None => return Err(Erro::NaoEncontrado),
        }
    };
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Receita::de(l, Some(&regra)))))
}

async fn busca(tx: &mut nucleo::banco::Tx, s: &Sessao, id: Uuid) -> Resposta<Option<Linha>> {
    Ok(sqlx::query_as::<_, Linha>(concat!(
        "select ",
        colunas!(),
        "from receitas r",
        gente!(),
        "where r.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .map(Linha::assentada))
}

#[derive(Deserialize)]
pub struct Filtro {
    situacao: Option<String>,
    cursor: Option<Uuid>,
}

/// O que a lista mostra: os nomes, sem a dose. Para ler inteira, abre-se a receita.
#[derive(sqlx::FromRow, Serialize)]
struct NaLista {
    id: Uuid,
    paciente_id: Uuid,
    paciente: String,
    situacao: String,
    cuidado: bool,
    remedios: Vec<String>,
    #[serde(with = "rfc3339")]
    criada_em: OffsetDateTime,
    #[serde(with = "rfc3339::option")]
    assinada_em: Option<OffsetDateTime>,
}

const PAGINA: usize = 20;

/// As receitas de quem escreve, da mais nova para a mais antiga. As dos colegas ficam no prontuário do paciente.
pub async fn minhas(State(app): State<App>, Quem(s): Quem, Busca(f): Busca<Filtro>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerProntuario)?;
    let profissional = s.exige_profissional()?;
    if f.situacao.as_deref().is_some_and(|x| !["rascunho", "assinada", "cancelada"].contains(&x)) {
        return Err(Erro::invalido("pedido_invalido", "Escolha rascunho, assinada ou cancelada."));
    }
    let mut tx = app.tx(&s).await?;
    let mut itens: Vec<NaLista> = sqlx::query_as(
        "select r.id, r.paciente_id, coalesce(p.nome_social, p.nome) as paciente, r.situacao, r.cuidado, r.criada_em, r.assinada_em, \
             array(select i ->> 'nome' from jsonb_array_elements(r.itens) i) as remedios \
         from receitas r join pacientes p on p.id = r.paciente_id \
         where r.profissional_id = $1 and ($2::text is null or r.situacao = $2) \
             and ($3::uuid is null or (r.criada_em, r.id) < (select u.criada_em, u.id from receitas u where u.id = $3)) \
         order by r.criada_em desc, r.id desc limit $4",
    )
    .bind(profissional)
    .bind(f.situacao)
    .bind(f.cursor)
    .bind(i64::try_from(PAGINA + 1).unwrap_or(21))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mais = itens.len() > PAGINA;
    itens.truncate(PAGINA);
    let cursor = itens.last().filter(|_| mais).map(|r| r.id);
    Ok(Json(json!({ "itens": itens, "cursor": cursor })))
}

/// O que esta pessoa mais receita, já com o jeito de tomar. Sai das últimas duzentas receitas que ela assinou, e só
/// entra o que ela escreveu igual pelo menos duas vezes. Não olha paciente nenhum: é hábito de quem escreve, não
/// sugestão para o caso.
pub async fn costumo(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let mut tx = app.tx(&s).await?;
    let itens: Vec<(Value, i64)> = sqlx::query_as(
        "with u as (select i.value - 'trecho' as item, r.assinada_em from \
             (select itens, assinada_em from receitas where profissional_id = $1 and situacao = 'assinada' \
              order by criada_em desc, id desc limit 200) r, jsonb_array_elements(r.itens) i) \
         select (array_agg(item order by assinada_em desc))[1], count(*) from u \
         where coalesce(item ->> 'no_papel', '') || coalesce(item ->> 'instrucao', '') <> '' \
         group by lower(item ->> 'nome'), item ->> 'no_papel', item ->> 'instrucao' having count(*) >= 2 \
         order by 2 desc, max(assinada_em) desc limit 6",
    )
    .bind(profissional)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let (mut itens, vezes): (Vec<Value>, Vec<i64>) = itens.into_iter().unzip();
    let mut lista = Value::Array(std::mem::take(&mut itens));
    papel::frases_de(&mut lista, false);
    let itens: Vec<Value> = lista
        .as_array()
        .into_iter()
        .flatten()
        .zip(vezes)
        .map(|(item, vezes)| json!({ "item": item, "vezes": vezes }))
        .collect();
    Ok(Json(json!({ "itens": itens })))
}

pub async fn le(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::VerProntuario)?;
    let regra = Regra::nova(&app, &s).await?;
    let leitura = leitura::comeca(&s, id).await;
    let mut tx = app.tx(&s).await?;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let l = sqlx::query_as::<_, Linha>(concat!(
        "select ",
        colunas!(),
        ", case when $3 then anota_leitura($4, r.paciente_id) end as anotou from receitas r",
        gente!(),
        "where r.id = $2 and (r.profissional_id = any($5)) is not true"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .bind(leitura.nova)
    .bind(s.usuario)
    .bind(outra.profissionais)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    leitura.fecha(tx).await?;
    Ok(Json(Receita::de(l, Some(&regra))))
}

/// Só o rascunho, e só de quem escreveu. A assinada se cancela, com motivo, e fica.
pub async fn apaga(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let mut tx = app.tx(&s).await?;
    // A leitura enxerga a receita como estava antes de apagar.
    let (de, situacao): (Uuid, String) = sqlx::query_as(
        "with tira as ( \
             delete from receitas where id = $2 and profissional_id = $3 and situacao = 'rascunho' returning id), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $4, $5, 'apagou_receita', 'receita', tira.id from tira) \
         select profissional_id, situacao from receitas where id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(profissional)
    .bind(novo_id())
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if de != profissional {
        return Err(Erro::SemAcesso);
    }
    if situacao != "rascunho" {
        return Err(ja_assinada());
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    itens: Vec<Item>,
}

fn ja_assinada() -> Erro {
    Erro::conflito("assinada", "Esta receita já foi assinada. Para mudar, cancele e faça outra.")
}

/// Rascunho: sem histórico a cada salvamento, como na evolução.
pub async fn grava(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(mut e): Corpo<Mudanca>,
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let regra = Regra::nova(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let cuidado: bool = sqlx::query_scalar("select cuidado from receitas where id = $1")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    arruma(&mut e.itens, cuidado, &regra)?;
    // A leitura enxerga a receita como estava antes da gravação: daí saem a versão antiga e o motivo da recusa.
    let mut l = sqlx::query_as::<_, Linha>(concat!(
        "with muda as ( \
             update receitas set itens = $4, versao = versao + 1 \
             where id = $2 and versao = $3 and profissional_id = $5 and situacao = 'rascunho' returning versao) \
         select ",
        colunas!(),
        ", (select versao from muda) as nova from receitas r",
        gente!(),
        "where r.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .bind(e.versao)
    .bind(Jsonb(&e.itens))
    .bind(profissional)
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
        l.itens = Jsonb(e.itens);
    } else if l.versao - 1 != e.versao || l.itens.0 != e.itens {
        // Uma versão à frente com os mesmos itens é o mesmo envio, repetido por queda de rede.
        return Err(Erro::VersaoAntiga);
    }
    Ok(Json(Receita::de(l, Some(&regra))))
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
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::Prescrever)?;
    s.exige_profissional()?;
    app.exige_pin(&s, &e.pin).await?;
    let caneta = Caneta::da_pessoa(&app, &s, &e.pin).await?;
    Box::pin(assina_com(&app, &s, id, e.versao, &e.cientes, &caneta)).await.map(Json)
}

/// O nome de como a pessoa é chamada, só o primeiro.
fn paciente_de(l: &Linha) -> &str {
    let nome =
        l.paciente["nome_social"].as_str().filter(|n| !n.is_empty()).or_else(|| l.paciente["nome"].as_str());
    nome.and_then(|n| n.split_whitespace().next()).unwrap_or("quem está na ficha")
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
    if l.enganado {
        return Err(Erro::conflito(
            "paciente_errado",
            "O atendimento desta receita foi marcado como paciente errado. Apague este rascunho e faça outra na ficha certa.",
        ));
    }
    if l.itens.is_empty() {
        return Err(Erro::invalido("receita_vazia", "Ponha ao menos um item antes de assinar."));
    }
    if l.cuidado {
        cuidado::sem_remedio(&l.itens, &regra.catalogo)?;
        return match l.itens.iter().position(|i| !cuidado::completo(i)) {
            Some(n) => Err(Erro::invalido("falta_como_fazer", format!("Item {}: diga como fazer.", n + 1))),
            None => Ok(vec![]),
        };
    }
    if let Some(e) = regra.relido(l).trava(paciente_de(l)).or_else(|| passado.trava(paciente_de(l))) {
        return Err(e);
    }
    if let Some(n) = l.soltos().first() {
        return Err(jeito::solta(&l.itens[*n].nome));
    }
    if let Some(m) = dentro::na_receita(&l.itens, &regra.catalogo) {
        return Err(Erro::invalido("remedio_dentro", m));
    }
    if let Some(f) = regra.faltas(&l.itens).first() {
        return Err(f.erro());
    }
    let mut vistos = regra.avisos(l);
    avisos::confere(&mut vistos, cientes)?;
    Ok(vistos)
}

/// O PIN já passou. Lê e confere, desenha e assina os papéis sem transação aberta, e confere tudo de novo na hora de
/// gravar: a alergia registrada nesse meio-tempo também trava.
pub async fn assina_com(
    app: &App,
    s: &Sessao,
    id: Uuid,
    versao: i32,
    cientes: &[Ciente],
    caneta: &Caneta,
) -> Resposta<Receita> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let regra = Regra::nova(app, s).await?;
    let mut tx = app.tx(s).await?;
    let cuidado = prescreve_cuidado(&mut tx, profissional).await?;
    let l = busca(&mut tx, s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if l.cuidado != cuidado {
        return Err(nao_receita("Sua profissão de agora"));
    }
    let outra = areas::de_outra(&mut tx, s).await?;
    let passado = l.passado(&mut tx, s, &regra, &outra).await?;
    confere(&l, &regra, &passado, profissional, versao, cientes)?;
    l.responde_ao_texto(&mut tx, &regra).await?;
    areas::exige_registro(&mut tx, profissional).await?;
    let partes = Partes::busca(&mut tx, app, s, l.paciente_id, profissional).await?;
    tx.commit().await?;
    let (com_certificado, a_mao) = partes.da_receita(id, &l.itens, l.cuidado, caneta);
    let digital = !com_certificado.is_empty();
    let mut prontos = papeis::prepara(&partes.casa, caneta, com_certificado).await?;
    prontos.extend(papeis::prepara(&partes.casa, &Caneta::de_tinta(), a_mao).await?);
    // A hora que está no papel é a que fica na receita e no resumo.
    let quando = partes.casa.agora;

    let mut tx = app.tx(s).await?;
    // Travar o paciente espera quem estiver registrando alergia nele e segura a próxima até a assinatura fechar.
    // Vai num comando à parte porque só o comando seguinte enxerga o que acabou de ser gravado.
    sqlx::query(
        "select from receitas r join pacientes p on p.id = r.paciente_id where r.id = $1 for update of p, r",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let l = busca(&mut tx, s, id).await?.ok_or(Erro::NaoEncontrado)?;
    let passado = l.passado(&mut tx, s, &regra, &outra).await?;
    let vistos = confere(&l, &regra, &passado, profissional, versao, cientes)?;
    l.responde_ao_texto(&mut tx, &regra).await?;
    let json = |r: Result<Value, serde_json::Error>| r.map_err(|e| Erro::Interno(e.to_string()));
    let (itens, avisos) = (json(serde_json::to_value(&l.itens.0))?, json(serde_json::to_value(&vistos))?);
    let dono = Dono { clinica: s.clinica.id, id, paciente: l.paciente_id, profissional, quando };
    let r = resumo::de_receita(&dono, &itens, &avisos);
    sqlx::query(
        "with assina as ( \
             update receitas set situacao = 'assinada', itens = $4, avisos_vistos = $5, assinada_em = $6, \
                 assinada_por = $3, resumo_hash = $7, versao = versao + 1 where id = $2) \
         insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id, detalhe) \
         values ($1, $8, $3, 'assinou_receita', 'receita', $2, \
             jsonb_build_object('avisos', $9::int, 'certificado', $10::boolean))",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(s.usuario)
    .bind(&itens)
    .bind(&avisos)
    .bind(quando)
    .bind(r.as_slice())
    .bind(novo_id())
    .bind(i32::try_from(vistos.len()).unwrap_or(i32::MAX))
    .bind(digital)
    .execute(&mut *tx)
    .await?;
    papeis::grava(&mut tx, s, &prontos).await?;
    let l = busca(&mut tx, s, id).await?.ok_or(Erro::NaoEncontrado)?;
    tx.commit().await?;
    Ok(Receita { aviso_certificado: caneta.aviso, ..Receita::de(l, None) })
}

#[derive(Deserialize)]
pub struct Cancelamento {
    versao: i32,
    pin: String,
    motivo: String,
}

pub async fn cancela(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(e): Corpo<Cancelamento>,
) -> Resposta<Json<Receita>> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let motivo = aceita(e.motivo, 500)?.trim().to_owned();
    if motivo.chars().count() < 3 {
        return Err(Erro::invalido("falta_motivo", "Diga por que está cancelando."));
    }
    app.exige_pin(&s, &e.pin).await?;
    let mut tx = app.tx(&s).await?;
    // O motivo fica na receita, não no histórico geral: pode ter dado de saúde.
    let cancelou: Option<i32> = sqlx::query_scalar(
        "with muda as ( \
             update receitas set situacao = 'cancelada', cancelada_em = now(), cancelada_por = $4, \
                 cancelada_motivo = $5, versao = versao + 1 \
             where id = $2 and versao = $3 and profissional_id = $6 and situacao = 'assinada' returning id, versao), \
         hist as ( \
             insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) \
             select $1, $7, $4, 'cancelou_receita', 'receita', muda.id from muda) \
         select versao from muda",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(e.versao)
    .bind(s.usuario)
    .bind(motivo)
    .bind(profissional)
    .bind(novo_id())
    .fetch_optional(&mut *tx)
    .await?;
    if cancelou.is_some() {
        papeis::cancela(&mut tx, "receita", id).await?;
    }
    let l = busca(&mut tx, &s, id).await?.ok_or(Erro::NaoEncontrado)?;
    if cancelou.is_none() {
        return Err(if l.profissional_id != profissional {
            Erro::SemAcesso
        } else if l.situacao == "rascunho" {
            Erro::conflito("nao_assinada", "Só dá para cancelar receita assinada.")
        } else if l.situacao == "cancelada" {
            Erro::conflito("cancelada", "Esta receita já foi cancelada.")
        } else {
            Erro::VersaoAntiga
        });
    }
    tx.commit().await?;
    Ok(Json(Receita::de(l, None)))
}
