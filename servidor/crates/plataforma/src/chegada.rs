//! Quem ainda está chegando: em que etapa, há quantos dias, com quem e o que falta. O que já foi feito vem do uso da
//! própria clínica, em sim ou não. Ninguém daqui abre o que ela cadastrou. Aqui também moram as três respostas da
//! abertura e as cartas dos primeiros dias.

use axum::{Json, extract::State};
use nucleo::{
    Erro, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    sessao::novo_token,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{
    Casa,
    alertas::{Sinal, sinal},
    cartas::{Carta, Silvea},
    clinicas::historia,
    pecas::veio,
    quem::{Atende, Quem},
};

/// As cinco paradas do contrato, com o nome que a tela mostra.
const ETAPAS: [(&str, &str); 5] = [
    ("dados", "Dados da clínica"),
    ("modulos", "Recursos escolhidos"),
    ("migracao", "Dados do sistema antigo"),
    ("equipe", "Equipe dentro"),
    ("primeiro_dia", "Primeiro dia acompanhado"),
];
/// Antes disto a etapa está só andando.
const PARADA_DIAS: i64 = 5;
/// Até quando a clínica que já paga continua em chegada, se o primeiro recebimento não veio.
const CHEGANDO_DIAS: i32 = 45;

/// As três respostas de quem abre pela página: com quem trabalha, quem paga a consulta e de onde vem.
#[derive(Deserialize)]
pub struct Respostas {
    com: String,
    recebe: String,
    vem: String,
}
impl Respostas {
    /// Quem diz que tem secretária ou equipe precisa do jeito com equipe, e quem trabalha só, do de uma pessoa.
    pub fn confere(&self, jeito: &str) -> Resposta<()> {
        let vale = ["sozinho", "secretaria", "equipe"].contains(&&*self.com)
            && (self.com == "sozinho") == (jeito == "sozinho")
            && ["particular", "convenio", "os_dois"].contains(&&*self.recebe)
            && ["agora", "sistema"].contains(&&*self.vem);
        if vale { Ok(()) } else { Err(Erro::invalido("resposta_desconhecida", "Escolha uma das respostas.")) }
    }
    pub async fn guarda(&self, tx: &mut Tx, clinica: Uuid) -> Resposta<()> {
        sqlx::query("select responde_a_chegada($1, $2, $3, $4)")
            .bind(clinica)
            .bind(&self.com)
            .bind(&self.recebe)
            .bind(&self.vem)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }
}

/// A carta do dia, escrita pelo passo em que a clínica está agora. Nada quando ela perdeu o sentido, ou quando a pessoa
/// não quer mais. O segredo do link que para as cartas nasce aqui, e no banco fica só o resumo.
pub(crate) async fn carta(
    casa: &Casa,
    clinica: Uuid,
    tipo: &str,
    url: &str,
    prova: &str,
) -> Resposta<Option<Carta>> {
    let dia = tipo
        .strip_prefix("chegada_")
        .and_then(|d| d.parse().ok())
        .ok_or_else(|| Erro::Interno(format!("aviso desconhecido: {tipo}")))?;
    let (segredo, resumo) = novo_token()?;
    let passo: Option<String> = sqlx::query_scalar("select carta_da_chegada($1, $2, $3)")
        .bind(clinica)
        .bind(tipo)
        .bind(resumo.as_slice())
        .fetch_one(&casa.banco)
        .await?;
    Ok(passo
        .map(|p| Silvea::de(&casa.app).da_chegada(dia, url, &p, prova, &format!("{url}/#cartas={segredo}"))))
}

/// O passo como se fala dele para quem é da Silvea.
fn no_passo(passo: &str) -> &'static str {
    match passo {
        "pagar" => "o primeiro pagamento",
        "trazer" => "trazer os pacientes",
        "horario" => "o horário",
        "precos" => "os preços",
        "convenio" => "os convênios",
        "equipe" => "a equipe",
        "marcar" => "o primeiro horário marcado",
        "atender" => "a primeira consulta",
        "receber" => "o primeiro recebimento",
        _ => "",
    }
}

/// Quem já pagou, parou antes do primeiro horário e não voltou. Uma clínica por incidente, e ele fecha quando ela anda.
pub(crate) async fn paradas(tx: &mut Tx, dias: i64) -> Resposta<Vec<Sinal>> {
    let l: Vec<(Uuid, String, String, i64)> = sqlx::query_as(
        "select c.id, c.nome, x.onde, floor(extract(epoch from now() - coalesce(x.mexeu_em, x.aberta_em)) / 86400)::bigint as dias \
         from chegada_por_dentro(array(select p.clinica_id from primeiros_passos p join contratos k on k.clinica_id = p.clinica_id \
             where p.aberta_em between now() - make_interval(days => $2) and now() - make_interval(days => $1) \
               and k.situacao in ('implantacao', 'ativa', 'atencao') and not k.a_pagar)) x join clinicas c on c.id = x.clinica_id \
         where x.onde not in ('pagar', 'atender', 'receber', 'pronto') and coalesce(x.mexeu_em, x.aberta_em) < now() - make_interval(days => $1) \
         order by 4 desc limit 50",
    )
    .bind(i32::try_from(dias).unwrap_or(i32::MAX / 2).min(3650))
    .bind(CHEGANDO_DIAS)
    .fetch_all(&mut **tx)
    .await?;
    Ok(l.into_iter()
        .map(|(id, nome, onde, dias)| Sinal {
            chave: id.to_string(),
            ..sinal(
                "clinica_parou",
                format!("{nome} parou na chegada"),
                format!(
                    "Falta {}, e ninguém mexe há {dias} dias. Em Chegada há uma mensagem pronta para mandar.",
                    no_passo(&onde)
                ),
            )
        })
        .collect())
}

fn etapa(passo: i16) -> &'static str {
    usize::try_from(passo - 1).ok().and_then(|i| ETAPAS.get(i)).map_or("dados", |e| e.0)
}

#[derive(FromRow)]
struct Uma {
    id: Uuid,
    nome: String,
    passo: i16,
    passo_desde: OffsetDateTime,
    dias: i64,
    quem_id: Option<Uuid>,
    quem_nome: Option<String>,
    versao: i32,
    area: bool,
    implantando: bool,
    telefone: Option<String>,
    responsavel: String,
}
/// O que a própria clínica conta da chegada dela: as respostas, o passo e quando alguém mexeu por último.
#[derive(FromRow)]
struct Dentro {
    clinica_id: Uuid,
    com: Option<String>,
    recebe: Option<String>,
    vem: Option<String>,
    aberta_em: Option<OffsetDateTime>,
    onde: String,
    mexeu_em: Option<OffsetDateTime>,
}
#[derive(FromRow, Default, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)]
struct Feito {
    clinica_id: Uuid,
    equipe: bool,
    pacientes: bool,
    agenda: bool,
    atendeu: bool,
    recebeu: bool,
}

/// O primeiro que falta, na ordem em que uma clínica chega.
/// Médico só de convênio recebe da operadora, semanas depois: atendeu, chegou.
fn trava(area: bool, f: Feito, so_convenio: bool, dias: i64) -> Option<String> {
    let falta = [
        (area, "a área da clínica"),
        (f.equipe, "o primeiro profissional"),
        (f.pacientes, "o primeiro paciente"),
        (f.agenda, "o primeiro horário na agenda"),
        (f.atendeu, "o primeiro atendimento encerrado"),
        (f.recebeu || so_convenio, "o primeiro recebimento"),
    ]
    .into_iter()
    .find(|(ok, _)| !ok)?
    .1;
    (dias >= PARADA_DIAS).then(|| format!("Há {dias} dias na mesma etapa. Falta {falta}."))
}

async fn itens(tx: &mut Tx, so: Option<Uuid>) -> Resposta<Vec<Value>> {
    let l: Vec<Uma> = sqlx::query_as(
        "select c.id, c.nome, k.passo, k.passo_desde, greatest(0, floor(extract(epoch from now() - k.passo_desde) / 86400))::bigint as dias, \
           u.id as quem_id, u.nome as quem_nome, k.versao, k.area is not null as area, k.situacao = 'implantacao' as implantando, k.telefone, k.responsavel \
         from contratos k join clinicas c on c.id = k.clinica_id left join plataforma_usuarios u on u.id = k.cuida_id \
           left join primeiros_passos p on p.clinica_id = k.clinica_id \
         where (k.situacao = 'implantacao' or k.a_pagar or (k.situacao in ('ativa', 'atencao') and p.aberta_em > now() - make_interval(days => $2))) \
           and ($1::uuid is null or c.id = $1) order by k.passo_desde, c.id limit 300",
    )
    .bind(so)
    .bind(CHEGANDO_DIAS)
    .fetch_all(&mut **tx)
    .await?;
    let ids: Vec<Uuid> = l.iter().map(|c| c.id).collect();
    let feitos: Vec<Feito> =
        sqlx::query_as("select * from chegada_das_clinicas($1)").bind(&ids).fetch_all(&mut **tx).await?;
    let dentro: Vec<Dentro> =
        sqlx::query_as("select * from chegada_por_dentro($1)").bind(&ids).fetch_all(&mut **tx).await?;
    let por_dia = |t: OffsetDateTime| (OffsetDateTime::now_utc() - t).whole_days().max(0);
    Ok(l.iter()
        .filter_map(|c| {
            let d = dentro.iter().find(|d| d.clinica_id == c.id);
            // Quem já paga e já recebeu o primeiro dinheiro chegou: sai daqui sozinha.
            if so.is_none() && !c.implantando && d.is_some_and(|d| d.onde == "pronto") {
                return None;
            }
            let f = feitos.iter().find(|f| f.clinica_id == c.id).copied().unwrap_or_default();
            Some(json!({
                "clinica": { "id": c.id, "nome": c.nome }, "etapa": etapa(c.passo),
                "desde": c.passo_desde.format(&Rfc3339).ok(), "dias": c.dias,
                "quem": c.quem_id.map(|id| json!({ "id": id, "nome": c.quem_nome })),
                "feito": {
                    "area": c.area, "equipe": f.equipe, "pacientes": f.pacientes, "agenda": f.agenda,
                    "primeiro_atendimento": f.atendeu, "primeiro_recebimento": f.recebeu,
                },
                "trava": trava(c.area, f, d.is_some_and(|d| d.recebe.as_deref() == Some("convenio")), c.dias), "versao": c.versao,
                "telefone": c.telefone, "responsavel": c.responsavel,
                // As três respostas, e onde a clínica está agora. Nada do que ela escreveu.
                "dentro": d.map(|d| json!({
                    "com": d.com, "recebe": d.recebe, "vem": d.vem, "onde": d.onde, "falta": no_passo(&d.onde),
                    "aberta": d.aberta_em.is_some(), "parada_dias": d.mexeu_em.or(d.aberta_em).map(por_dia),
                })),
            }))
        })
        .collect())
}

pub async fn implantacao(State(casa): State<Casa>, _q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let itens = itens(&mut tx, None).await?;
    tx.commit().await?;
    let etapas: Vec<Value> = ETAPAS.iter().map(|(id, nome)| json!({ "id": id, "nome": nome })).collect();
    Ok(Json(json!({ "etapas": etapas, "itens": itens })))
}

#[derive(Deserialize)]
pub struct Mudar {
    versao: i32,
    etapa: Option<String>,
    /// Quem da Silvea acompanha a chegada. Nulo tira.
    #[serde(default, deserialize_with = "veio")]
    quem: Option<Option<Uuid>>,
}
/// Quando a clínica está pronta, quem muda a situação para ativa é a tela da clínica.
pub async fn muda(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho(clinica): Caminho<Uuid>,
    Corpo(m): Corpo<Mudar>,
) -> Resposta<Json<Value>> {
    let passo = match m.etapa.as_deref() {
        None => None,
        Some(e) => Some(
            (1i16..)
                .zip(ETAPAS)
                .find(|(_, x)| x.0 == e)
                .map(|x| x.0)
                .ok_or_else(|| Erro::invalido("etapa_desconhecida", "Escolha uma etapa da lista."))?,
        ),
    };
    let mut tx = casa.tx().await?;
    let antes = itens(&mut tx, Some(clinica)).await?.pop().ok_or(Erro::NaoEncontrado)?;
    let mudou = sqlx::query(
        "update contratos set passo = coalesce($3, passo), cuida_id = case when $4 then $5 else cuida_id end, versao = versao + 1 \
         where clinica_id = $1 and versao = $2 and (situacao in ('implantacao', 'ativa', 'atencao') or a_pagar)",
    )
    .bind(clinica)
    .bind(m.versao)
    .bind(passo)
    .bind(m.quem.is_some())
    .bind(m.quem.flatten())
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        let e = Erro::from(e);
        if e.regra() == Some("contratos_cuida_id_fkey") { Erro::NaoEncontrado } else { e }
    })?
    .rows_affected();
    if mudou == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let v = itens(&mut tx, Some(clinica)).await?.pop().ok_or(Erro::NaoEncontrado)?;
    let foto = |v: &Value| json!({ "etapa": v["etapa"], "quem": v["quem"]["nome"] });
    historia(&mut tx, &q, "mudou_chegada", clinica, json!({ "de": foto(&antes), "para": foto(&v) })).await?;
    tx.commit().await?;
    Ok(Json(v))
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn trava_diz_o_primeiro_que_falta() {
        let f = Feito { equipe: true, pacientes: true, recebeu: true, ..Feito::default() };
        assert_eq!(trava(true, f, false, 4), None, "quatro dias é o normal");
        assert_eq!(
            trava(true, f, false, 9).unwrap(),
            "Há 9 dias na mesma etapa. Falta o primeiro horário na agenda."
        );
        assert!(trava(false, f, false, 9).unwrap().contains("a área"));
        let tudo = Feito { agenda: true, atendeu: true, ..f };
        assert_eq!(trava(true, tudo, false, 90), None);
        let sem_receber = Feito { recebeu: false, ..tudo };
        assert!(trava(true, sem_receber, false, 9).unwrap().contains("recebimento"));
        assert_eq!(trava(true, sem_receber, true, 90), None, "o convênio paga depois");
        assert_eq!((etapa(1), etapa(5), etapa(9)), ("dados", "primeiro_dia", "dados"));
    }
}
