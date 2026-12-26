//! Os últimos Pix que caíram na conta da clínica, lidos na hora. Serve para quem pagou direto pela chave, sem o código
//! da cobrança: a pessoa da equipe vê o que caiu e diz de qual conta é. Quem pagou e o recado passam pela tela e não
//! ficam guardados em lugar nenhum.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::{Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    erro::{Busca, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{FromRow, types::Json as J};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Fim, MODULO, Veio, codigos, decide, fala, fecha, prende};
use crate::{
    credito::{self, se_parte},
    extrato,
    tipos::Hora,
};
use fala::{Banco, Caiu, Recusa};

/// Quem abre e fecha a lista várias vezes não vira enxurrada no banco.
const VALE: Duration = Duration::from_secs(10);
/// Mais do que isto na tela ninguém lê.
const CABEM: usize = 200;

struct Olhada {
    quando: Instant,
    versao: i32,
    pix: Vec<Caiu>,
}
/// Por clínica e quantos dias. Só na memória, por segundos.
static OLHADAS: Mutex<Option<HashMap<(Uuid, u8), Olhada>>> = Mutex::new(None);

#[derive(FromRow)]
struct Ligada {
    segredos: Vec<u8>,
    versao: i32,
    de: OffsetDateTime,
    agora: OffsetDateTime,
}

async fn ligada(app: &App, s: &Sessao, dias: u8) -> Resposta<Ligada> {
    let mut tx = app.tx(s).await?;
    let l = sqlx::query_as(
        "select segredos, versao, now() as agora, \
           ((now() at time zone $1)::date - $2::int)::timestamp at time zone $1 as de from pix_banco where ligada",
    )
    .bind(&s.clinica.fuso)
    .bind(i32::from(dias) - 1)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    l.ok_or_else(|| Erro::conflito("banco_desligado", "O banco da clínica não está ligado."))
}

fn guardada(chave: (Uuid, u8), versao: i32) -> Option<Vec<Caiu>> {
    let mut o = OLHADAS.lock().unwrap_or_else(PoisonError::into_inner);
    let o = o.get_or_insert_default();
    o.retain(|_, v| v.quando.elapsed() < VALE);
    o.get(&chave).filter(|v| v.versao == versao).map(|v| v.pix.clone())
}

async fn pergunta(app: &App, s: &Sessao, dias: u8) -> Resposta<Result<Vec<Caiu>, Recusa>> {
    let l = ligada(app, s, dias).await?;
    let chave = (s.clinica.id, dias);
    if let Some(v) = guardada(chave, l.versao) {
        return Ok(Ok(v));
    }
    let segredos = fala::abre(app, s.clinica.id, &l.segredos)?;
    let banco = Banco { app, clinica: s.clinica.id, versao: l.versao, s: &segredos };
    let mut pix = match banco.caiu(l.de, l.agora).await {
        Ok(p) => p,
        Err(r) => return Ok(Err(r)),
    };
    pix.sort_by_key(|p| std::cmp::Reverse(p.quando));
    pix.truncate(CABEM);
    OLHADAS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_default()
        .insert(chave, Olhada { quando: Instant::now(), versao: l.versao, pix: pix.clone() });
    Ok(Ok(pix))
}

/// Há banco que só responde pelos códigos que ele criou: o que veio direto pela chave se vê no aplicativo dele.
async fn conta_tudo(app: &App, s: &Sessao) -> Resposta<bool> {
    let mut tx = app.tx(s).await?;
    let r: Option<bool> = sqlx::query_scalar(
        "select coalesce((mostra ->> 'lista')::boolean, true) from pix_banco where ligada",
    )
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    r.ok_or_else(|| Erro::conflito("banco_desligado", "O banco da clínica não está ligado."))
}

/// Os que o banco contou, um por um, pelo código feito aqui. Já têm conta: é o que a Silvea anotou quando caíram.
async fn pelo_codigo(app: &App, s: &Sessao, dias: u8) -> Resposta<Vec<Value>> {
    let mut tx = app.tx(s).await?;
    let v: Vec<(String, i64, OffsetDateTime, bool, J<Value>)> = sqlx::query_as(
        "select x.numero, x.valor, x.entrou_em, x.porque is not distinct from 'devolvido', \
           jsonb_build_object('id', l.id, 'descricao', l.descricao, 'valor', l.valor, 'dia', l.dia, \
             'conferir', x.situacao = 'conferir' and x.visto_em is null, \
             'desfeita', x.situacao <> 'conferir' and l.situacao <> 'confirmado', \
             'paciente', case when p.id is not null then jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) end) \
         from pix_entrou x join lancamentos l on l.id = x.lancamento_id left join pacientes p on p.id = l.paciente_id \
         where x.entrou_em >= ((now() at time zone $1)::date - $2::int)::timestamp at time zone $1 \
         order by x.entrou_em desc, x.id desc limit $3",
    )
    .bind(&s.clinica.fuso)
    .bind(i32::from(dias) - 1)
    .bind(i64::try_from(CABEM).unwrap_or(200))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(v.into_iter()
        .map(|(numero, valor, quando, devolvido, J(conta))| {
            json!({ "numero": numero, "valor": valor, "quando": Hora(quando), "nome": null, "recado": null,
                "devolvido": devolvido, "conta": conta, "ja_no_caixa": null, "sugere": [] })
        })
        .collect())
}

/// Uma conta que pode ser a deste Pix.
#[derive(FromRow)]
struct Aberta {
    valor: i64,
    /// Mensalidade do plano só fecha com o valor inteiro.
    parte: bool,
    situacao: String,
    /// Dias entre a conta e hoje: na dúvida, a mais perto vem antes.
    longe: i32,
    dia_utc: OffsetDateTime,
    nomes: Vec<String>,
    mostra: J<Value>,
}

/// As contas que combinam com o Pix, a mais provável primeiro. O nome de quem pagou vale mais que o valor sozinho.
fn combinam<'a>(p: &Caiu, contas: &'a [Aberta]) -> Vec<(&'a Aberta, bool)> {
    let texto = format!("{} {}", p.nome.as_deref().unwrap_or(""), p.recado.as_deref().unwrap_or(""));
    let mut v: Vec<(&Aberta, bool)> = contas
        .iter()
        .filter(|c| c.situacao == "previsto")
        .map(|c| (c, c.nomes.iter().any(|n| extrato::paga_por(&texto, n))))
        .filter(|(c, nome)| c.valor == p.valor || *nome && c.parte)
        .collect();
    v.sort_by_key(|(c, nome)| (!(*nome && c.valor == p.valor), !*nome, c.valor.abs_diff(p.valor), c.longe));
    v.truncate(3);
    v
}

#[derive(Deserialize)]
pub struct Quais {
    dias: Option<u8>,
}

/// `GET /pix/ultimos?dias=`: hoje, ou até sete dias.
pub async fn ultimos(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Quais>) -> Resposta<Json<Value>> {
    s.exige(Permissao::VerFinanceiro)?;
    app.exige_modulo(&s, MODULO).await?;
    let dias = q.dias.unwrap_or(1).clamp(1, 7);
    if !conta_tudo(&app, &s).await? {
        let itens = pelo_codigo(&app, &s, dias).await?;
        return Ok(Json(json!({ "itens": itens, "abertas": [], "parou": null, "nao_conta": true })));
    }
    let pix = match pergunta(&app, &s, dias).await? {
        Ok(p) => p,
        Err(r) => return Ok(Json(json!({ "itens": [], "abertas": [], "parou": r.diz }))),
    };
    let numeros: Vec<&str> = pix.iter().map(|p| &*p.numero).collect();
    let mut tx = app.tx(&s).await?;
    let marcas: Vec<Option<&str>> = pix.iter().map(|p| p.marca.as_deref()).collect();
    let marcas = codigos::das_marcas(&mut tx, &marcas).await?;
    // De quem já é: o que a Silvea anotou, ou o que o código diz. O que uma pessoa reabriu volta a ficar solto.
    let de_quem: Vec<(String, J<Value>)> = sqlx::query_as(
        "select n.numero, jsonb_build_object('id', l.id, 'descricao', l.descricao, 'situacao', l.situacao, 'dia', l.dia, 'valor', l.valor, \
             'conferir', x.situacao is not distinct from 'conferir', \
             'paciente', case when p.id is not null then jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome)) end) \
         from unnest($1::text[], $2::uuid[]) n(numero, marca) left join pix_entrou x on x.numero = n.numero \
         join lancamentos l on l.id = coalesce(x.lancamento_id, n.marca) left join pacientes p on p.id = l.paciente_id \
         where l.situacao = 'confirmado' or x.situacao = 'conferir' and x.visto_em is null",
    )
    .bind(&numeros)
    .bind(&marcas)
    .fetch_all(&mut *tx)
    .await?;
    let de_quem: HashMap<String, Value> = de_quem.into_iter().map(|(n, J(v))| (n, v)).collect();
    // As contas abertas por perto, e as que alguém já confirmou na mão sem dizer qual Pix era.
    let contas: Vec<Aberta> = sqlx::query_as(concat!(
        "select l.valor, ",
        se_parte!(),
        " as parte, l.situacao, abs(l.dia - h.hoje) as longe, l.dia::timestamp at time zone 'UTC' as dia_utc, \
           array_remove(array[p.nome, p.nome_social, f.responsavel_nome, t.nome], null) as nomes, \
           jsonb_build_object('id', l.id, 'descricao', l.descricao, 'valor', l.valor, 'vence_em', l.vence_em, 'versao', l.versao, \
             'inteira', not ",
        se_parte!(),
        ", 'paciente', jsonb_build_object('id', p.id, 'nome', coalesce(p.nome_social, p.nome))) as mostra \
         from (select (now() at time zone $1)::date as hoje) h join lancamentos l on l.dia between h.hoje - 60 and h.hoje + 30 \
         join pacientes p on p.id = l.paciente_id left join pacientes_ficha f on f.paciente_id = p.id \
         left join animais a on a.paciente_id = p.id left join tutores t on t.id = a.tutor_id \
         where l.tipo = 'entrada' and l.convenio_id is null and l.parte_de is null and l.credito_de is null \
           and (l.situacao = 'previsto' or l.situacao = 'confirmado' and l.forma = 'pix' and l.dia >= h.hoje - 8 \
             and not exists (select 1 from pix_entrou x where x.lancamento_id = l.id)) \
         order by longe, l.id limit 2000",
    ))
    .bind(&s.clinica.fuso)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut na_mao: Vec<&Aberta> = contas.iter().filter(|c| c.situacao == "confirmado").collect();
    let itens: Vec<Value> = pix
        .iter()
        .map(|p| {
            let conta = de_quem.get(&p.numero);
            // Um pagamento feito na mão explica um Pix só.
            let ja = conta.is_none().then(|| {
                na_mao
                    .iter()
                    .position(|c| c.valor == p.valor && (c.dia_utc - p.quando).whole_hours().abs() <= 36)
                    .map(|i| na_mao.remove(i).mostra.0.clone())
            });
            let sugere: Vec<Value> = if conta.is_some() || p.devolvido {
                vec![]
            } else {
                combinam(p, &contas)
                    .into_iter()
                    .map(|(c, nome)| {
                        let mut v = c.mostra.0.clone();
                        v["pelo_nome"] = json!(nome);
                        v
                    })
                    .collect()
            };
            json!({ "numero": p.numero, "valor": p.valor, "quando": Hora(p.quando), "nome": p.nome, "recado": p.recado,
                "devolvido": p.devolvido, "conta": conta, "ja_no_caixa": ja.flatten(), "sugere": sugere })
        })
        .collect();
    // Quando nada combina, a pessoa procura pelo nome.
    let abertas: Vec<&Value> =
        contas.iter().filter(|c| c.situacao == "previsto").take(300).map(|c| &c.mostra.0).collect();
    Ok(Json(json!({ "itens": itens, "abertas": abertas, "parou": null })))
}

#[derive(Deserialize)]
pub struct Desta {
    numero: String,
    lancamento_id: Uuid,
    versao: i32,
}

/// `POST /pix/ultimos`: uma pessoa diz que aquele Pix é desta conta. O valor e o dia vêm do banco, nunca da tela.
pub async fn e_desta(State(app): State<App>, Quem(s): Quem, Corpo(d): Corpo<Desta>) -> Resposta<Json<Value>> {
    s.exige(Permissao::EditarFinanceiro)?;
    app.exige_modulo(&s, MODULO).await?;
    let nao_achou = || Erro::conflito("pix_sumiu", "O banco não achou este Pix. Atualize a lista.");
    if d.numero.is_empty() || d.numero.len() > 64 || !d.numero.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(nao_achou());
    }
    if !conta_tudo(&app, &s).await? {
        return Err(nao_achou());
    }
    let l = ligada(&app, &s, 1).await?;
    let segredos = fala::abre(&app, s.clinica.id, &l.segredos)?;
    let p = Banco { app: &app, clinica: s.clinica.id, versao: l.versao, s: &segredos }
        .este(&d.numero)
        .await
        .map_err(|r| Erro::conflito("banco_recusou", r.diz))?
        .ok_or_else(nao_achou)?;
    if p.devolvido {
        return Err(Erro::conflito("pix_devolvido", "Este Pix foi devolvido, inteiro ou em parte."));
    }
    match fecha_esta(&app, &s, &d, &p, true).await {
        // O dia em que caiu está num repasse já fechado: conta hoje.
        Err(e) if e.regra() == Some("mes_fechado") => fecha_esta(&app, &s, &d, &p, false).await,
        r => r,
    }
    .map(Json)
    .map_err(crate::tipos::traduz)
}

async fn fecha_esta(app: &App, s: &Sessao, d: &Desta, p: &Caiu, no_dia: bool) -> Resposta<Value> {
    let mut tx = app.tx(s).await?;
    let versao: Option<i32> = sqlx::query_scalar("select versao from lancamentos where id = $1 for update")
        .bind(d.lancamento_id)
        .fetch_optional(&mut *tx)
        .await?;
    let versao = versao.ok_or(Erro::NaoEncontrado)?;
    // Cada Pix fecha uma conta só. O de uma conta que voltou a esperar está livre de novo.
    let de: Option<(Uuid, bool)> = sqlx::query_as(
        "select x.lancamento_id, l.situacao = 'confirmado' from pix_entrou x join lancamentos l on l.id = x.lancamento_id \
         where x.numero = $1 for update of x",
    )
    .bind(&p.numero)
    .fetch_optional(&mut *tx)
    .await?;
    match de {
        // Dois cliques: o segundo encontra o que o primeiro fez.
        Some((conta, true)) if conta == d.lancamento_id => {
            return credito::como_ficou(&mut tx, d.lancamento_id).await;
        }
        Some((_, true)) => return Err(Erro::conflito("pix_ja_usado", "Este Pix já fechou outra conta.")),
        _ => {}
    }
    if versao != d.versao {
        return Err(Erro::VersaoAntiga);
    }
    let Some((id, c)) = prende(&mut tx, d.lancamento_id).await?.filter(|(id, _)| *id == d.lancamento_id)
    else {
        return Err(Erro::conflito("passo_invalido", "Só se recebe conta que ainda não entrou."));
    };
    match decide(&c, p.valor, false) {
        Fim::Baixa | Fim::Menos | Fim::Mais => {}
        Fim::Confere("valor") => {
            return Err(Erro::conflito(
                "valor_diferente",
                "O valor deste Pix não é o da conta, e esta conta não se parte. Receba na mão.",
            ));
        }
        _ => return Err(Erro::conflito("passo_invalido", "Só se recebe conta que ainda não entrou.")),
    }
    sqlx::query(
        "insert into pix_entrou (clinica_id, id, numero, lancamento_id, valor, entrou_em, situacao) values ($1, $2, $3, $4, $5, $6, 'baixou') \
         on conflict (clinica_id, numero) do update set lancamento_id = excluded.lancamento_id, situacao = 'baixou', porque = null, \
           visto_em = null, visto_por = null, versao = pix_entrou.versao + 1",
    )
    .bind(s.clinica.id)
    .bind(novo_id())
    .bind(&p.numero)
    .bind(id)
    .bind(p.valor)
    .bind(p.quando)
    .execute(&mut *tx)
    .await?;
    let v = Veio { valor: p.valor, quando: p.quando, fuso: &s.clinica.fuso, no_dia, por: Some(s.usuario) };
    fecha(&mut tx, s.clinica.id, id, &c, &v).await?;
    let r = credito::como_ficou(&mut tx, id).await?;
    tx.commit().await?;
    Ok(r)
}
