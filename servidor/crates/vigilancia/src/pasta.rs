//! A pasta que se mostra ao fiscal: o período inteiro num PDF, com as faltas à vista e sem nome de paciente.

use assinatura::{Casa, papeis};
use axum::{extract::State, response::Response};
use nucleo::{App, Resposta, Sessao, areas, auditoria, banco::Tx, erro::Busca, sessao::Quem};
use papel::{
    Celula, Coluna, Formato, Numero, Peca, Quadro, Relatorio, Tipo,
    escrita::{em_data, em_hora},
};
use serde_json::json;
use sqlx::FromRow;
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

use crate::{
    aparelhos::{Periodo, hoje},
    roteiros::NORMAS,
    tipos::{Dia, rotina},
};

const MAIOR: i64 = 186;

#[derive(FromRow)]
struct Turno {
    aparelho_id: Uuid,
    aparelho: String,
    onde: Option<String>,
    faixa: Option<String>,
    dia: Dia,
    turno: String,
    atual: Option<String>,
    minima: Option<String>,
    maxima: Option<String>,
    fora: Option<bool>,
    corrigida: Option<bool>,
    quando: Option<OffsetDateTime>,
    por: Option<String>,
}

#[derive(FromRow)]
struct Correcao {
    aparelho: String,
    dia: Dia,
    era: String,
    ficou: String,
    motivo: String,
    por: String,
}

#[derive(FromRow)]
struct Ocorrencia {
    aberta: Dia,
    o_que: String,
    acao: Option<String>,
    responsavel: Option<String>,
    conferida: Option<Dia>,
    por: Option<String>,
    como_ficou: Option<String>,
}

#[derive(FromRow)]
struct Respondido {
    dia: Dia,
    nome: String,
    sim: i16,
    nao: i16,
    por: String,
    itens: Option<String>,
}

/// O papel, o número, até quando, onde está e se já venceu.
type Validade = (String, Option<String>, Dia, Option<String>, bool);
/// O aparelho, onde fica, calibrado e revisado até.
type Revisao = (String, Option<String>, Option<Dia>, Option<Dia>);

#[derive(FromRow)]
struct Lote {
    numero: i32,
    dia: Dia,
    aparelho: String,
    metodo: String,
    quimico: Option<String>,
    biologico: Option<String>,
    situacao: String,
    por: String,
    pacotes: i64,
    recolhidos: i64,
}

fn falta(t: Option<&str>) -> Celula {
    t.map_or(Celula::Vazio, Celula::from)
}

fn quadro(titulo: &str, colunas: Vec<Coluna>, linhas: Vec<Vec<Celula>>) -> Quadro {
    Quadro { titulo: Some(titulo.into()), nota: None, colunas, linhas, total: None }
}

fn texto(t: &str, peso: u8) -> Coluna {
    Coluna { peso, ..Coluna::nova(t, Tipo::Texto) }
}

/// Um quadro por aparelho, uma linha por dia: é assim que se confere uma folha de geladeira.
fn temperaturas(l: &[Turno], fuso: UtcOffset) -> Vec<Quadro> {
    let mut sai: Vec<Quadro> = vec![];
    for do_aparelho in l.chunk_by(|a, b| a.aparelho_id == b.aparelho_id) {
        let Some(a) = do_aparelho.first() else { continue };
        let turnos: Vec<(&str, &str)> = [("manha", "Manhã"), ("tarde", "Tarde"), ("noite", "Noite")]
            .into_iter()
            .filter(|t| do_aparelho.iter().any(|x| x.turno == t.0))
            .collect();
        // Coluna vazia de ponta a ponta parece esquecimento a quem confere.
        let extremos = do_aparelho.iter().any(|x| x.minima.is_some() || x.maxima.is_some());
        let linhas = do_aparelho
            .chunk_by(|a, b| a.dia == b.dia)
            .map(|dia| {
                let mut l: Vec<Celula> = vec![dia.first().map_or(Celula::Vazio, |x| Celula::Data(x.dia.0))];
                for (t, _) in &turnos {
                    l.push(dia.iter().find(|x| x.turno == *t).map_or(Celula::Vazio, |x| leitura(x, fuso)));
                }
                let junta = |f: fn(&Turno) -> Option<&String>| {
                    let v: Vec<&str> = dia.iter().filter_map(f).map(String::as_str).collect();
                    if v.is_empty() { Celula::Vazio } else { Celula::Texto(v.join(" · ")) }
                };
                if extremos {
                    l.push(junta(|x| x.minima.as_ref()));
                    l.push(junta(|x| x.maxima.as_ref()));
                }
                let mut quem: Vec<&str> = dia.iter().filter_map(|x| x.por.as_deref()).collect();
                quem.dedup();
                l.push(Celula::Texto(quem.join(", ")));
                l
            })
            .collect();
        let mut colunas = vec![Coluna::nova("Dia", Tipo::Quando)];
        colunas.extend(turnos.iter().map(|t| texto(t.1, 3)));
        if extremos {
            colunas.extend([texto("Mínima", 2), texto("Máxima", 2)]);
        }
        colunas.push(texto("Quem leu", 4));
        let faixa =
            a.faixa.as_ref().map_or_else(|| "Sem faixa definida.".into(), |f| format!("Faixa de {f} °C."));
        let onde = a.onde.as_ref().map(|o| format!("{o}. ")).unwrap_or_default();
        sai.push(Quadro { nota: Some(format!("{onde}{faixa}")), ..quadro(&a.aparelho, colunas, linhas) });
    }
    sai
}

fn leitura(x: &Turno, fuso: UtcOffset) -> Celula {
    let (Some(atual), Some(quando)) = (&x.atual, x.quando) else { return "Sem leitura".into() };
    let hora = em_hora(quando.to_offset(fuso).time());
    let fora = if x.fora == Some(true) { ", fora da faixa" } else { "" };
    let corrigida = if x.corrigida == Some(true) { ", corrigida" } else { "" };
    Celula::Texto(format!("{atual} às {hora}{fora}{corrigida}"))
}

/// Minúscula e sem acento, letra por letra, para a posição não mudar.
fn dobra(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    }
}

/// Troca cada nome, inteiro como palavra, por "um paciente".
fn sem_nomes(t: &str, nomes: &[String]) -> String {
    let mut letras: Vec<char> = t.chars().collect();
    let troca: Vec<char> = "um paciente".chars().collect();
    for n in nomes {
        let n: Vec<char> = n.chars().map(dobra).collect();
        if n.len() < 4 {
            continue;
        }
        let mut i = 0;
        while i + n.len() <= letras.len() {
            let fim = i + n.len();
            let achou = letras.get(i..fim).is_some_and(|x| x.iter().map(|c| dobra(*c)).eq(n.iter().copied()))
                && !letras.get(i.wrapping_sub(1)).is_some_and(|c| c.is_alphanumeric())
                && !letras.get(fim).is_some_and(|c| c.is_alphanumeric());
            if achou {
                letras.splice(i..fim, troca.iter().copied());
            }
            // Pula o que acabou de escrever: numa ficha chamada "Paciente", a troca acharia a si mesma sem fim.
            i += if achou { troca.len() } else { 1 };
        }
    }
    letras.into_iter().collect()
}

/// Ninguém deveria escrever nome de paciente aqui, mas alguém escreve. A pasta sai da clínica: o nome não sai com ela.
async fn nomes_citados(tx: &mut Tx, textos: &[&str]) -> Resposta<Vec<String>> {
    let mut palavras: Vec<String> = textos
        .iter()
        .flat_map(|t| t.split(|c: char| !c.is_alphanumeric()))
        .filter(|p| p.chars().count() >= 2)
        .map(|p| p.chars().map(dobra).collect())
        .collect();
    palavras.sort_unstable();
    palavras.dedup();
    if palavras.is_empty() {
        return Ok(vec![]);
    }
    // O nome inteiro, e o primeiro com o último, que é como se fala de alguém.
    let mut l: Vec<String> = sqlx::query_scalar(
        "select distinct x.n from (select nome as n from pacientes union all select nome_social from pacientes \
             where nome_social is not null) p cross join lateral (values (trim(p.n)), \
             (split_part(trim(p.n), ' ', 1) || ' ' || reverse(split_part(reverse(trim(p.n)), ' ', 1)))) x(n) \
         where split_part(sem_acento(trim(p.n)), ' ', 1) = any ($1) and (x.n = trim(p.n) or position(' ' in trim(p.n)) > 0)",
    )
    .bind(palavras)
    .fetch_all(&mut **tx)
    .await?;
    l.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    Ok(l)
}

fn do_indicador(quimico: Option<&str>, biologico: Option<&str>) -> (&'static str, &'static str) {
    (
        match quimico {
            Some("passou") => "Passou",
            Some(_) => "Falhou",
            None => "Sem resultado",
        },
        match biologico {
            Some("negativo") => "Negativo",
            Some("positivo") => "Positivo",
            Some(_) => "Incubando",
            None => "Não levou",
        },
    )
}

struct Tudo {
    turnos: Vec<Turno>,
    correcoes: Vec<Correcao>,
    ocorrencias: Vec<Ocorrencia>,
    respostas: Vec<Respondido>,
    lotes: Vec<Lote>,
    papeis: Vec<Validade>,
    aparelhos: Vec<Revisao>,
}

async fn busca(tx: &mut Tx, s: &Sessao, de: Dia, ate: Dia, esteriliza: bool) -> Resposta<Tudo> {
    let fuso = &s.clinica.fuso;
    let turnos = sqlx::query_as(
        "select a.id as aparelho_id, a.nome as aparelho, a.onde, replace(trim_scale(a.de)::text, '.', ',') || ' a ' || replace(trim_scale(a.ate)::text, '.', ',') as faixa, \
             t.dia, t.turno, replace(trim_scale(l.atual)::text, '.', ',') as atual, replace(trim_scale(l.minima)::text, '.', ',') as minima, \
             replace(trim_scale(l.maxima)::text, '.', ',') as maxima, l.fora, l.corrige is not null as corrigida, l.quando, u.nome as por \
         from vig_turnos($1, $2, $3) t join vig_aparelhos a on a.id = t.aparelho_id \
         left join vig_leituras l on l.id = t.leitura_id left join usuarios u on u.id = l.por \
         where t.comecou or l.id is not null \
         order by sem_acento(a.nome), a.id, t.dia, array_position('{manha,tarde,noite}', t.turno)",
    )
    .bind(de)
    .bind(ate)
    .bind(fuso)
    .fetch_all(&mut **tx)
    .await?;
    let correcoes = sqlx::query_as(
        "select a.nome as aparelho, l.dia, replace(trim_scale(v.atual)::text, '.', ',') as era, \
             replace(trim_scale(l.atual)::text, '.', ',') as ficou, l.motivo, u.nome as por \
         from vig_leituras l join vig_leituras v on v.id = l.corrige join vig_aparelhos a on a.id = l.aparelho_id \
         join usuarios u on u.id = l.por where l.dia between $1 and $2 order by l.quando",
    )
    .bind(de)
    .bind(ate)
    .fetch_all(&mut **tx)
    .await?;
    // Entra também a que ficou aberta de antes: esconder isso do fiscal seria pior que mostrar.
    let ocorrencias = sqlx::query_as(
        "select (o.aberta_em at time zone $3)::date as aberta, o.o_que, o.acao, r.nome as responsavel, \
             (o.conferida_em at time zone $3)::date as conferida, f.nome as por, o.como_ficou \
         from vig_ocorrencias o left join usuarios r on r.id = o.responsavel_id left join usuarios f on f.id = o.conferida_por \
         where (o.aberta_em at time zone $3)::date <= $2 and (o.conferida_em is null or (o.conferida_em at time zone $3)::date >= $1) \
         order by o.aberta_em, o.id",
    )
    .bind(de)
    .bind(ate)
    .bind(fuso)
    .fetch_all(&mut **tx)
    .await?;
    let respostas = sqlx::query_as(
        "select (r.quando at time zone $3)::date as dia, r.nome, r.sim, r.nao, u.nome as por, \
             (select string_agg((i ->> 'texto') || coalesce(' ' || (i ->> 'nota'), ''), ' | ' order by n) \
              from jsonb_array_elements(r.itens) with ordinality x(i, n) where i ->> 'resposta' = 'nao') as itens \
         from vig_respostas r join usuarios u on u.id = r.por \
         where (r.quando at time zone $3)::date between $1 and $2 order by r.quando, r.id",
    )
    .bind(de)
    .bind(ate)
    .bind(fuso)
    .fetch_all(&mut **tx)
    .await?;
    let lotes = if esteriliza {
        sqlx::query_as(
            "select c.numero, (c.quando at time zone $3)::date as dia, a.nome as aparelho, c.metodo, c.quimico, c.biologico, c.situacao, \
                 u.nome as por, (select count(*) from vig_pacotes p where p.ciclo_id = c.id) as pacotes, \
                 (select count(*) from vig_pacotes p where p.ciclo_id = c.id and p.recolhido_em is not null) as recolhidos \
             from vig_ciclos c join vig_aparelhos a on a.id = c.aparelho_id join usuarios u on u.id = c.por \
             where (c.quando at time zone $3)::date between $1 and $2 order by c.quando, c.id",
        )
        .bind(de)
        .bind(ate)
        .bind(fuso)
        .fetch_all(&mut **tx)
        .await?
    } else {
        vec![]
    };
    let papeis = sqlx::query_as(
        "select nome, numero, vence_em, onde, vence_em < (now() at time zone $1)::date from vig_papeis where ativo \
         order by vence_em, id",
    )
    .bind(fuso)
    .fetch_all(&mut **tx)
    .await?;
    let aparelhos = sqlx::query_as(
        "select nome, onde, calibrado_ate, revisado_ate from vig_aparelhos where ativo order by sem_acento(nome), id",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(Tudo { turnos, correcoes, ocorrencias, respostas, lotes, papeis, aparelhos })
}

impl Tudo {
    fn textos(&mut self) -> Vec<&mut String> {
        let mut l: Vec<&mut String> = self.correcoes.iter_mut().map(|c| &mut c.motivo).collect();
        for o in &mut self.ocorrencias {
            l.push(&mut o.o_que);
            l.extend([&mut o.acao, &mut o.como_ficou].into_iter().flatten());
        }
        l.extend(self.respostas.iter_mut().filter_map(|r| r.itens.as_mut()));
        l
    }
}

fn monta(t: &Tudo, fuso: UtcOffset) -> (Vec<Numero>, Vec<Quadro>) {
    let pedidas = t.turnos.len();
    let feitas = t.turnos.iter().filter(|x| x.atual.is_some()).count();
    let abertas = t.ocorrencias.iter().filter(|o| o.conferida.is_none()).count();
    let vencidos = t.papeis.iter().filter(|p| p.4).count();
    let numero = |rotulo: &str, valor: String, detalhe: Option<String>| Numero {
        rotulo: rotulo.into(),
        valor: Celula::Texto(valor),
        detalhe,
    };
    let numeros = vec![
        numero("Leituras de temperatura", feitas.to_string(), Some(format!("de {pedidas} pedidas"))),
        numero("Ocorrências", t.ocorrencias.len().to_string(), Some(format!("abertas: {abertas}"))),
        numero("Roteiros respondidos", t.respostas.len().to_string(), None),
        numero(
            "Papéis em dia",
            (t.papeis.len() - vencidos).to_string(),
            Some(format!("vencidos: {vencidos}")),
        ),
    ];
    let mut q = temperaturas(&t.turnos, fuso);
    let data = |t: &str| Coluna::nova(t, Tipo::Quando);
    let dia = |d: Option<Dia>| d.map_or(Celula::Vazio, |d| Celula::Data(d.0));
    if !t.correcoes.is_empty() {
        q.push(quadro(
            "Leituras corrigidas",
            vec![
                data("Dia"),
                texto("Aparelho", 3),
                texto("Era", 1),
                texto("Ficou", 1),
                texto("Por quê", 5),
                texto("Quem", 3),
            ],
            t.correcoes
                .iter()
                .map(|c| {
                    vec![
                        Celula::Data(c.dia.0),
                        falta(Some(&c.aparelho)),
                        falta(Some(&c.era)),
                        falta(Some(&c.ficou)),
                        falta(Some(&c.motivo)),
                        falta(Some(&c.por)),
                    ]
                })
                .collect(),
        ));
    }
    if !t.ocorrencias.is_empty() {
        q.push(quadro(
            "Ocorrências",
            vec![
                data("Aberta em"),
                texto("O que aconteceu", 5),
                texto("O que foi feito", 5),
                texto("Responsável", 2),
                data("Conferida em"),
                texto("Como ficou", 4),
            ],
            t.ocorrencias
                .iter()
                .map(|o| {
                    let como = match (&o.como_ficou, &o.por) {
                        (Some(c), Some(p)) => Celula::Texto(format!("{c} Conferiu: {p}.")),
                        _ => "Ainda aberta".into(),
                    };
                    vec![
                        Celula::Data(o.aberta.0),
                        falta(Some(&o.o_que)),
                        falta(o.acao.as_deref()),
                        falta(o.responsavel.as_deref()),
                        dia(o.conferida),
                        como,
                    ]
                })
                .collect(),
        ));
    }
    if !t.respostas.is_empty() {
        q.push(quadro(
            "Roteiros respondidos",
            vec![
                data("Dia"),
                texto("Roteiro", 3),
                Coluna::nova("Sim", Tipo::Numero),
                Coluna::nova("Não", Tipo::Numero),
                texto("O que não estava em ordem", 7),
                texto("Quem respondeu", 2),
            ],
            t.respostas
                .iter()
                .map(|r| {
                    vec![
                        Celula::Data(r.dia.0),
                        falta(Some(&r.nome)),
                        Celula::Inteiro(r.sim.into()),
                        Celula::Inteiro(r.nao.into()),
                        falta(r.itens.as_deref()),
                        falta(Some(&r.por)),
                    ]
                })
                .collect(),
        ));
    }
    if !t.lotes.is_empty() {
        q.push(quadro(
            "Esterilização",
            vec![
                texto("Lote", 1),
                data("Dia"),
                texto("Aparelho", 3),
                texto("Método", 3),
                texto("Químico", 2),
                texto("Biológico", 2),
                texto("Situação", 3),
                Coluna::nova("Pacotes", Tipo::Numero),
                texto("Quem preparou", 3),
            ],
            t.lotes.iter().map(do_lote).collect(),
        ));
    }
    if !t.papeis.is_empty() {
        q.push(quadro(
            "Papéis e validades",
            vec![
                texto("Papel", 4),
                texto("Número", 2),
                data("Vence em"),
                texto("Situação", 1),
                texto("Onde está", 4),
            ],
            t.papeis
                .iter()
                .map(|(nome, numero, vence, onde, vencido)| {
                    vec![
                        falta(Some(nome)),
                        falta(numero.as_deref()),
                        Celula::Data(vence.0),
                        (if *vencido { "Vencido" } else { "Em dia" }).into(),
                        falta(onde.as_deref()),
                    ]
                })
                .collect(),
        ));
    }
    if !t.aparelhos.is_empty() {
        q.push(quadro(
            "Aparelhos",
            vec![texto("Aparelho", 4), texto("Onde fica", 4), data("Calibrado até"), data("Revisado até")],
            t.aparelhos
                .iter()
                .map(|(nome, onde, cal, rev)| {
                    vec![falta(Some(nome)), falta(onde.as_deref()), dia(*cal), dia(*rev)]
                })
                .collect(),
        ));
    }
    (numeros, q)
}

fn do_lote(l: &Lote) -> Vec<Celula> {
    let (q, b) = do_indicador(l.quimico.as_deref(), l.biologico.as_deref());
    let situacao = match l.situacao.as_str() {
        "liberado" => "Liberado".to_owned(),
        "reprovado" => format!("Reprovado, {} recolhidos", l.recolhidos),
        _ => "Esperando".to_owned(),
    };
    vec![
        Celula::Texto(l.numero.to_string()),
        Celula::Data(l.dia.0),
        falta(Some(&l.aparelho)),
        falta(Some(&l.metodo)),
        q.into(),
        b.into(),
        Celula::Texto(situacao),
        Celula::Inteiro(l.pacotes),
        falta(Some(&l.por)),
    ]
}

pub async fn pasta(State(app): State<App>, Quem(s): Quem, Busca(p): Busca<Periodo>) -> Resposta<Response> {
    rotina(&app, &s).await?;
    let esteriliza = app.modulo_ligado(&s, "esterilizacao").await?;
    let mut tx = app.tx(&s).await?;
    let (de, ate) = p.fecha(hoje(&mut tx, &s).await?, 30, MAIOR)?;
    let mut t = busca(&mut tx, &s, de, ate, esteriliza).await?;
    let ditos: Vec<String> = t.textos().into_iter().map(|t| t.clone()).collect();
    let nomes = nomes_citados(&mut tx, &ditos.iter().map(String::as_str).collect::<Vec<_>>()).await?;
    for x in t.textos() {
        *x = sem_nomes(x, &nomes);
    }
    let vacina = areas::alguma(&areas::da_casa(&mut tx).await?, &["medica", "veterinaria"]);
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4Deitado);
    let d = json!({ "de": "pasta", "do_dia": de, "ao_dia": ate });
    auditoria::registra(&mut tx, &s, "imprimiu", "clinica", Some(s.clinica.id), Some(d)).await?;
    tx.commit().await?;
    let (numeros, mut quadros) = monta(&t, casa.agora.offset());
    quadros.push(quadro(
        "Normas consultadas",
        vec![texto("Norma", 3), texto("Assunto", 5), texto("Texto oficial conferido em", 2)],
        NORMAS
            .iter()
            .filter(|n| esteriliza || n.id != "rdc15")
            .filter(|n| vacina || !["rdc197", "rede_de_frio"].contains(&n.id))
            .map(|n| vec![n.nome.into(), n.assunto.into(), Celula::Texto(conferida(n.conferida_em))])
            .collect(),
    ));
    let peca = Peca::Relatorio(Relatorio {
        titulo: "Vigilância em dia".into(),
        periodo: Some(format!("De {} a {}", em_data(de.0), em_data(ate.0))),
        filtros: vec![],
        numeros,
        quadros,
        definicoes: vec![],
        por: Some(s.nome.clone()),
    });
    let nome = format!("vigilancia-{}-a-{}", de.0, ate.0);
    Ok(papeis::resposta(casa.imprime(peca).await?, &nome))
}

/// `2026-12-22` vira `22/12/2026`.
fn conferida(d: &str) -> String {
    d.rsplit('-').collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nome_de_paciente_sai_e_o_resto_fica() {
        let n = ["Nair Coelho".to_owned(), "Ana".to_owned(), "José Lima".to_owned()];
        assert_eq!(
            sem_nomes("A NAIR COÊLHO caiu. nair coelhoso não.", &n),
            "A um paciente caiu. nair coelhoso não."
        );
        assert_eq!(sem_nomes("Jose Lima e José Lima", &n), "um paciente e um paciente");
        assert_eq!(sem_nomes("Ana trocou a semana", &n), "Ana trocou a semana");
    }

    #[test]
    fn ficha_chamada_paciente_nao_prende_a_pasta() {
        assert_eq!(sem_nomes("O paciente caiu.", &["Paciente".to_owned()]), "O um paciente caiu.");
    }

    #[test]
    fn geladeira_trocada_por_outra_de_mesmo_nome_tem_o_seu_quadro() {
        let turno = |id: u128, faixa: &str| Turno {
            aparelho_id: Uuid::from_u128(id),
            aparelho: "Geladeira".into(),
            onde: None,
            faixa: Some(faixa.into()),
            dia: Dia(time::macros::date!(2026 - 12 - 22)),
            turno: "manha".into(),
            atual: None,
            minima: None,
            maxima: None,
            fora: None,
            corrigida: None,
            quando: None,
            por: None,
        };
        let q = temperaturas(&[turno(1, "2 a 8"), turno(2, "15 a 25")], UtcOffset::UTC);
        let notas: Vec<_> = q.iter().filter_map(|q| q.nota.as_deref()).collect();
        assert_eq!(notas, ["Faixa de 2 a 8 °C.", "Faixa de 15 a 25 °C."]);
    }

    #[test]
    fn dia_da_norma_sai_como_no_papel() {
        assert_eq!(conferida("2026-12-22"), "22/12/2026");
    }
}
