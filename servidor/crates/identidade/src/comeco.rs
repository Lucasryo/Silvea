//! Os primeiros trinta dias vistos por dentro: as três respostas, o que já aconteceu de verdade e o que cada pessoa
//! dispensou. Quem escolhe o que mostrar é a tela; daqui sai só sim, não e quantos, nunca de quem.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao as P, Resposta,
    banco::Tx,
    clinica::DoEndereco,
    erro::Corpo,
    sessao::{Quem, Sessao, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as J;

/// Depois disto a chegada acabou, e nada daqui aparece.
const DIAS: i32 = 45;
/// Os dias em que a gerência vê o que a clínica já fez, e até quando.
const MARCOS: [(i32, i32); 3] = [(7, 14), (14, 30), (30, DIAS)];
/// O que se dispensa ou se termina. O que não está aqui não se guarda.
const DICAS: &[&str] = &[
    "comecar",
    "pin",
    "registro",
    "ensaio",
    "papel",
    "guia",
    "caixa",
    "equipe",
    "dois_passos",
    // As ideias dos marcos: a recusada num dia não volta no outro.
    "ideia_pix",
    "ideia_online",
    "ideia_relatorios",
    "marco_7",
    "marco_14",
    "marco_30",
];

/// A clínica já andou: marcou alguém ou encerrou uma consulta. É isto, e nunca o aparelho nem a data, que tira o
/// "Primeiro dia" das telas.
macro_rules! comecou {
    () => {
        "(exists (select from compromissos where situacao <> 'cancelado') or exists (select from atendimentos where situacao = 'encerrado'))"
    };
}

#[derive(sqlx::FromRow)]
struct Chegada {
    com: Option<String>,
    recebe: Option<String>,
    vem: Option<String>,
    respondido: bool,
    /// Zero no dia em que abriu. Nulo enquanto falta pagar.
    dia: Option<i32>,
    versao: i32,
    /// Quantas pessoas o plano aceita. Nulo é sem limite.
    cabem: Option<i32>,
}

async fn chegada(tx: &mut Tx) -> Resposta<Option<Chegada>> {
    Ok(sqlx::query_as(
        "select coalesce(p.com, case when a.jeito = 'sozinho' then 'sozinho' end) as com, p.recebe, p.vem, \
           p.respondido_em is not null as respondido, p.versao, \
           teto_do_limite(p.clinica_id, 'pessoas') as cabem, \
           (now() at time zone c.fuso)::date - (p.aberta_em at time zone c.fuso)::date as dia \
         from primeiros_passos p join clinicas c on c.id = p.clinica_id left join clinica_areas a on a.clinica_id = p.clinica_id",
    )
    .fetch_optional(&mut **tx)
    .await?)
}

/// O que já aconteceu. `guia_de` é o convênio da primeira guia que espera, e some quando a clínica já tratou de uma.
/// Cada pergunta para na primeira linha que acha, e as contas param em poucas.
async fn fatos(tx: &mut Tx, s: &Sessao) -> Resposta<J<Value>> {
    Ok(sqlx::query_scalar(concat!(
        "select jsonb_build_object('marcou', ",
        comecou!(),
        ", \
           'encerradas', (select count(*) from (select from atendimentos where situacao = 'encerrado' limit 5) x), \
           'receitou', exists (select from receitas where situacao = 'assinada' and profissional_id = $2), \
           'papel_completo', (select nullif(trim(k.endereco), '') is not null and coalesce(nullif(trim(k.cnpj), ''), f.cpf) is not null \
               from clinicas k left join clinica_ficha f on f.clinica_id = k.id where k.id = $3), \
           'guia_de', case when $5 and not exists (select from guias where digitada_em is not null) \
               and not exists (select from producao where convenio_id is not null and entrega_id is not null) \
             then (select p.convenio_id from producao p where p.convenio_id is not null and p.situacao = 'aguarda' \
               and p.lancamento_id is null and p.parte_de is null order by p.dia, p.id limit 1) end, \
           'guia_ha', (select h.dia - min(p.dia) from producao p where $5 and p.convenio_id is not null and p.situacao = 'aguarda' \
               and p.lancamento_id is null and p.parte_de is null), \
           'recebeu_hoje', $4 and exists (select from lancamentos where tipo = 'entrada' and situacao = 'confirmado' \
               and dia = (now() at time zone c.fuso)::date and confirmado_em > now() - interval '1 day'), \
           'fechou', exists (select from auditoria where acao = 'conferiu_gaveta'), \
           'acabou_o_dia', extract(hour from now() at time zone c.fuso) >= 16 and not exists (select from compromissos h \
               where h.inicio > now() and h.inicio < ((now() at time zone c.fuso)::date + 1)::timestamp at time zone c.fuso \
                 and h.situacao in ('marcado', 'confirmado', 'chegou', 'atendimento')), \
           'equipe', (select count(*) from usuarios where ativo), \
           'dois_passos', exists (select from fatores where usuario_id = $1 and ligado_em is not null), \
           'pix_do_banco', exists (select from pix_banco where ligada), \
           'marca_online', exists (select from tipos_atendimento where ativo and online)) \
         from clinicas c cross join lateral (select (now() at time zone c.fuso)::date as dia) h where c.id = $3"
    ))
    .bind(s.usuario)
    .bind(s.profissional)
    .bind(s.clinica.id)
    .bind(s.permissoes.tem(P::ReceberNoBalcao) || s.permissoes.tem(P::VerFinanceiro))
    .bind([P::ReceberNoBalcao, P::GerenciarLotesTiss, P::EditarFinanceiro].iter().any(|x| s.permissoes.tem(*x)))
    .fetch_one(&mut **tx)
    .await?)
}

/// O que a clínica já fez desde que abriu. Só para a gerência dela, e o dinheiro só para quem já vê o dinheiro.
async fn marco(tx: &mut Tx, s: &Sessao, dia: i32) -> Resposta<Option<J<Value>>> {
    let Some((n, _)) = MARCOS.iter().find(|(de, ate)| (*de..*ate).contains(&dia)) else { return Ok(None) };
    if !s.permissoes.tem(P::ConfigurarModulos) {
        return Ok(None);
    }
    Ok(Some(
        sqlx::query_scalar(
            "select jsonb_build_object('dia', $1::int, \
               'pacientes', (select count(*) from pacientes), \
               'horarios', (select count(*) from compromissos where situacao <> 'cancelado' and criado_em >= p.aberta_em), \
               'consultas', (select count(*) from atendimentos where situacao = 'encerrado' and encerrado_em >= p.aberta_em), \
               'papeis', (select count(*) from receitas where situacao = 'assinada' and assinada_em >= p.aberta_em) \
                 + (select count(*) from documentos where situacao in ('emitido', 'aguarda_paciente', 'assinado') and emitido_em >= p.aberta_em), \
               'recebido', case when $2 then (select coalesce(sum(valor), 0)::bigint from lancamentos where tipo = 'entrada' \
                 and situacao = 'confirmado' and trazido_de is null and confirmado_em >= p.aberta_em) end) \
             from primeiros_passos p",
        )
        .bind(n)
        .bind(s.permissoes.tem(P::VerFinanceiro))
        .fetch_one(&mut **tx)
        .await?,
    ))
}

/// `GET /primeiros-passos`. Acabada a chegada, ou em clínica de antes disto, só fica dito se ela atende convênio e se já
/// começou.
pub async fn ve(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let comecou: bool = sqlx::query_scalar(concat!("select ", comecou!())).fetch_one(&mut *tx).await?;
    let c = match chegada(&mut tx).await? {
        Some(c) if c.dia.is_none_or(|d| d < DIAS) => c,
        c => {
            let recebe = c.and_then(|c| c.recebe);
            return Ok(Json(json!({ "recebe": recebe, "acabou": true, "comecou": comecou })));
        }
    };
    let (fatos, marco) = match c.dia {
        // Quem ainda vai pagar só vê as próprias respostas.
        None => (None, None),
        Some(d) => (Some(fatos(&mut tx, &s).await?), marco(&mut tx, &s, d).await?),
    };
    let vistos: Vec<String> = sqlx::query_scalar("select dica from primeiros_vistos where usuario_id = $1")
        .bind(s.usuario)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({
        "com": c.com, "recebe": c.recebe, "vem": c.vem, "respondido": c.respondido, "versao": c.versao, "cabem": c.cabem,
        "dia": c.dia, "fatos": fatos, "marco": marco, "vistos": vistos,
        "comecou": comecou,
    })))
}

#[derive(Deserialize)]
pub struct Respostas {
    com: String,
    recebe: String,
    vem: String,
}
impl Respostas {
    fn confere(&self) -> Resposta<()> {
        let vale = ["sozinho", "secretaria", "equipe"].contains(&&*self.com)
            && ["particular", "convenio", "os_dois"].contains(&&*self.recebe)
            && ["agora", "sistema"].contains(&&*self.vem);
        if vale { Ok(()) } else { Err(Erro::invalido("resposta_desconhecida", "Escolha uma das respostas.")) }
    }
}

/// `PUT /primeiros-passos`: as três respostas. Vale também antes do primeiro pagamento, e muda quantas vezes quiser.
pub async fn responde(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(r): Corpo<Respostas>,
) -> Resposta<StatusCode> {
    s.exige(P::ConfigurarModulos)?;
    r.confere()?;
    let mut tx = app.tx(&s).await?;
    // Quem diz com quem trabalha é a pessoa. O plano só diz quantas cabem.
    let cabem: Option<i32> = sqlx::query_scalar("select teto_do_limite($1, 'pessoas')")
        .bind(s.clinica.id)
        .fetch_one(&mut *tx)
        .await?;
    if cabem == Some(1) && r.com != "sozinho" {
        return Err(Erro::invalido(
            "so_uma_pessoa",
            "O plano de agora é para uma pessoa. Para trabalhar com mais gente, troque em Meu plano.",
        ));
    }
    sqlx::query(
        "insert into primeiros_passos as p (clinica_id, com, recebe, vem, respondido_em) values ($1, $2, $3, $4, now()) \
         on conflict (clinica_id) do update set com = excluded.com, recebe = excluded.recebe, vem = excluded.vem, \
           respondido_em = now(), versao = p.versao + 1",
    )
    .bind(s.clinica.id)
    .bind(&r.com)
    .bind(&r.recebe)
    .bind(&r.vem)
    .execute(&mut *tx)
    .await?;
    // O menu segue a resposta: Equipe e Salas só para quem tem com quem dividir. Com mais gente dentro, é equipe.
    sqlx::query(
        "update clinica_areas a set jeito = x.jeito, versao = a.versao + 1 \
         from (select case when $1 = 'sozinho' then 'sozinho' else 'equipe' end as jeito) x \
         where a.jeito <> x.jeito and (x.jeito = 'equipe' or (select count(*) from usuarios where ativo) < 2)",
    )
    .bind(&r.com)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Vi {
    dica: String,
}
/// `POST /primeiros-passos/visto`: esta pessoa dispensou o cartão, ou terminou o ensaio. Não aparece mais para ela.
pub async fn visto(State(app): State<App>, Quem(s): Quem, Corpo(v): Corpo<Vi>) -> Resposta<StatusCode> {
    if !DICAS.contains(&&*v.dica) {
        return Err(Erro::invalido("dica_desconhecida", "Este aviso não existe."));
    }
    let mut tx = app.tx(&s).await?;
    sqlx::query(
        "insert into primeiros_vistos (clinica_id, usuario_id, dica) values ($1, $2, $3) on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(&v.dica)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Parar {
    token: String,
}
/// `POST /cartas/parar`: o link do pé das cartas da chegada. Quem tem o link para as cartas daquela clínica, sem entrar,
/// e ele não serve para mais nada. Os avisos de segurança e de pagamento continuam.
pub async fn para(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    Corpo(p): Corpo<Parar>,
) -> Resposta<StatusCode> {
    let mut tx = app.tx_da_clinica(c.id).await?;
    let parou = p.token.len() == 64
        && sqlx::query(
            "update primeiros_passos set cartas = false \
             where exists (select from cartas_links l where l.resumo = $1 and l.expira_em > now())",
        )
        .bind(resume(&p.token).as_slice())
        .execute(&mut *tx)
        .await?
        .rows_affected()
            > 0;
    tx.commit().await?;
    if parou {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(Erro::invalido("link_vencido", "Este link não vale mais. Use o da carta mais nova."))
    }
}
