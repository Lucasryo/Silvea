//! Segundo fator: ligar, confirmar, desligar, códigos de reserva, aparelho de confiança e a regra da clínica.
//! O segredo só sai do banco com a chave do servidor. O código de reserva nem com ela: fica só o resumo.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Cargo, Erro, Permissao, Resposta, Sessao, auditoria,
    banco::Tx,
    clinica::Clinica,
    correio::{avisa_da_conta, avisa_pessoa},
    erro::{Caminho, Corpo},
    eventos::publica,
    fator::{self, Digitado, Guardado},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{
    equipe::{cuida_do_acesso, pega, tranca},
    senha::exige_senha,
};

fn assunto(clinica: Uuid, usuario: Uuid) -> String {
    format!("fator/{clinica}/{usuario}")
}

/// Segredo novo, ainda sem valer. Se havia um pela metade, some: alguém pode ter visto aquele QR.
pub async fn prepara(
    app: &App,
    tx: &mut Tx,
    clinica: &Clinica,
    usuario: Uuid,
    email: &str,
) -> Resposta<Value> {
    let segredo = fator::novo_segredo()?;
    let fechado = app.cofre()?.fecha(&assunto(clinica.id, usuario), &segredo)?;
    let fez = sqlx::query(
        "insert into fatores as f (clinica_id, usuario_id, segredo) values ($1, $2, $3) \
         on conflict (clinica_id, usuario_id) do update set segredo = excluded.segredo, erros = 0, trancas = 0, \
           preso_ate = null, ultimo_passo = 0 where f.ligado_em is null",
    )
    .bind(clinica.id)
    .bind(usuario)
    .bind(fechado)
    .execute(&mut **tx)
    .await?;
    if fez.rows_affected() == 0 {
        return Err(Erro::conflito("fator_ligado", "O segundo fator já está ligado."));
    }
    Ok(
        json!({ "otpauth": fator::otpauth(&clinica.nome, email, &segredo), "segredo": fator::base32(&segredo) }),
    )
}

/// Como a pessoa passou.
pub struct Passou {
    /// Foi por código de reserva, que se gastou.
    pub reserva: bool,
    /// Este código foi o que ligou o segundo fator: agora ela ganha os códigos de reserva.
    pub ligou: bool,
}

/// Confere o código com a linha presa: dez tentativas juntas são contadas uma a uma. Quando volta `Ok(Err(_))`, quem
/// chamou precisa fechar a transação antes de responder, senão o erro não conta.
pub async fn confere(
    app: &App,
    tx: &mut Tx,
    clinica: Uuid,
    usuario: Uuid,
    digitado: &str,
) -> Resposta<Result<Passou, Erro>> {
    let lido = match fator::le(digitado) {
        Ok(l) => l,
        // Nem tem forma de código: não gasta tentativa.
        Err(e) => return Ok(Err(e)),
    };
    let g: Guardado = sqlx::query_as(
        "select segredo, ligado_em is not null as ligado, ultimo_passo, erros, trancas, \
                ceil(extract(epoch from preso_ate - now()))::bigint as preso from fatores where usuario_id = $1 for update",
    )
    .bind(usuario)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| Erro::conflito("fator_desligado", "O segundo fator não está ligado."))?;
    if let Err(e) = g.solto() {
        return Ok(Err(e));
    }
    let cofre = app.cofre()?;
    let (passo, reserva) = match lido {
        Digitado::Codigo(c) => {
            let segredo = cofre.abre(&assunto(clinica, usuario), &g.segredo)?;
            (fator::confere(&segredo, &c, OffsetDateTime::now_utc().unix_timestamp(), g.ultimo_passo), false)
        }
        Digitado::Reserva(r) => {
            let gastou = sqlx::query(
                "update fator_reservas set usada_em = now() where usuario_id = $1 and resumo = any($2) and usada_em is null",
            )
            .bind(usuario)
            .bind(cofre.resumos(&assunto(clinica, usuario), &r))
            .execute(&mut **tx)
            .await?;
            ((gastou.rows_affected() == 1 && g.ligado).then_some(g.ultimo_passo), true)
        }
    };
    let (erros, trancas, preso) = if passo.is_some() { (0, 0, None) } else { g.errou() };
    sqlx::query(
        "update fatores set erros = $2, trancas = $3, preso_ate = now() + make_interval(secs => $4::float8), \
           ultimo_passo = coalesce($5, ultimo_passo), \
           ligado_em = case when $5 is null then ligado_em else coalesce(ligado_em, now()) end where usuario_id = $1",
    )
    .bind(usuario)
    .bind(erros)
    .bind(trancas)
    .bind(preso)
    .bind(passo)
    .execute(&mut **tx)
    .await?;
    Ok(match (passo, preso) {
        (Some(_), _) => Ok(Passou { reserva, ligou: !g.ligado }),
        (None, Some(segundos)) => Err(Erro::MuitasTentativas { segundos }),
        (None, None) => Err(fator::errado()),
    })
}

/// Dez códigos novos. Os antigos deixam de valer.
pub async fn reservas(app: &App, tx: &mut Tx, clinica: Uuid, usuario: Uuid) -> Resposta<Vec<String>> {
    let cofre = app.cofre()?;
    let assunto = assunto(clinica, usuario);
    let l = fator::reservas()?;
    let resumos: Vec<Vec<u8>> =
        l.iter().filter_map(|r| cofre.resumos(&assunto, &r.replace('-', "")).into_iter().next()).collect();
    sqlx::query("delete from fator_reservas where usuario_id = $1").bind(usuario).execute(&mut **tx).await?;
    sqlx::query(
        "insert into fator_reservas (clinica_id, usuario_id, resumo) select $1, $2, unnest($3::bytea[])",
    )
    .bind(clinica)
    .bind(usuario)
    .bind(resumos)
    .execute(&mut **tx)
    .await?;
    Ok(l)
}

#[derive(sqlx::FromRow)]
struct Aparelho {
    id: Uuid,
    nome: String,
    desde: OffsetDateTime,
    visto_em: OffsetDateTime,
    expira_em: OffsetDateTime,
}

/// Os navegadores em que a pessoa disse que confia.
pub async fn confiaveis(tx: &mut Tx, usuario: Uuid) -> Resposta<Vec<Value>> {
    let l: Vec<Aparelho> = sqlx::query_as(
        "select id, nome, desde, visto_em, expira_em from aparelhos_confiaveis \
         where usuario_id = $1 and expira_em > now() order by visto_em desc limit 30",
    )
    .bind(usuario)
    .fetch_all(&mut **tx)
    .await?;
    let hora = |t: OffsetDateTime| t.format(&Rfc3339).ok();
    Ok(l.into_iter()
        .map(|a| {
            json!({ "id": a.id, "nome": a.nome, "desde": hora(a.desde), "visto_em": hora(a.visto_em),
                    "expira_em": hora(a.expira_em) })
        })
        .collect())
}

pub async fn meu(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let (desde, exigido, restam): (Option<OffsetDateTime>, bool, i64) = sqlx::query_as(
        "select (select ligado_em from fatores where usuario_id = $1), \
                exists (select 1 from fator_exigido where $2 = any (cargos)), \
                (select count(*) from fator_reservas where usuario_id = $1 and usada_em is null)",
    )
    .bind(s.usuario)
    .bind(s.cargo.nome())
    .fetch_one(&mut *tx)
    .await?;
    let aparelhos = confiaveis(&mut tx, s.usuario).await?;
    tx.commit().await?;
    let hora = |t: OffsetDateTime| t.format(&Rfc3339).ok();
    Ok(Json(json!({
        "ligado": desde.is_some(), "desde": desde.and_then(hora), "exigido": exigido, "reservas": restam,
        "aparelhos": aparelhos, "disponivel": app.config.cofre.is_some(),
    })))
}

#[derive(Deserialize)]
pub struct Comecar {
    senha: String,
}

/// Sessão aberta numa mesa vazia não pode ligar o segundo fator de outra pessoa no celular errado: pede a senha.
pub async fn comeca(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Comecar>,
) -> Resposta<Json<Value>> {
    app.cofre()?;
    exige_senha(&app, &s, c.senha).await?;
    let mut tx = app.tx(&s).await?;
    esquece_erros(&mut tx, &s).await?;
    let r = prepara(&app, &mut tx, &s.clinica, s.usuario, &s.email).await?;
    tx.commit().await?;
    Ok(Json(r))
}

/// Acertou a senha: a conta de tentativas dela volta ao zero.
pub async fn esquece_erros(tx: &mut Tx, s: &Sessao) -> Resposta<()> {
    sqlx::query("delete from entradas where chave = $1")
        .bind(crate::tentativas::de_dentro(s.usuario).as_slice())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Codigo {
    codigo: String,
}

pub async fn confirma(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Codigo>,
) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let passou = match confere(&app, &mut tx, s.clinica.id, s.usuario, &c.codigo).await? {
        Ok(p) => p,
        Err(e) => {
            tx.commit().await?;
            return Err(e);
        }
    };
    if !passou.ligou {
        return Err(Erro::conflito("fator_ligado", "O segundo fator já está ligado."));
    }
    let l = reservas(&app, &mut tx, s.clinica.id, s.usuario).await?;
    // As outras telas dela entraram só com a senha.
    sqlx::query("delete from sessoes where usuario_id = $1 and token_hash <> $2")
        .bind(s.usuario)
        .bind(s.resumo_token.as_slice())
        .execute(&mut *tx)
        .await?;
    auditoria::registra(&mut tx, &s, "ligou_fator", "usuario", Some(s.usuario), None).await?;
    avisa_da_conta(&mut tx, s.usuario, "dois_passos").await?;
    publica(&mut tx, s.clinica.id, "sessao", s.usuario, 0).await?;
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, s.usuario).await;
    Ok(Json(json!({ "reservas": l })))
}

pub async fn novas_reservas(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Codigo>,
) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    match confere(&app, &mut tx, s.clinica.id, s.usuario, &c.codigo).await? {
        Err(e) => {
            tx.commit().await?;
            return Err(e);
        }
        // Só quem já ligou troca: quem está ligando passa por `confirmar`.
        Ok(p) if p.ligou => {
            return Err(Erro::conflito("fator_desligado", "Ligue o segundo fator antes."));
        }
        Ok(_) => {}
    }
    let l = reservas(&app, &mut tx, s.clinica.id, s.usuario).await?;
    auditoria::registra(&mut tx, &s, "trocou_reservas", "usuario", Some(s.usuario), None).await?;
    tx.commit().await?;
    Ok(Json(json!({ "reservas": l })))
}

#[derive(Deserialize)]
pub struct Desligar {
    senha: String,
    codigo: String,
}

/// Tira tudo de uma pessoa: segredo, reservas e aparelhos de confiança.
async fn tira(tx: &mut Tx, usuario: Uuid) -> Resposta<bool> {
    sqlx::query("delete from aparelhos_confiaveis where usuario_id = $1")
        .bind(usuario)
        .execute(&mut **tx)
        .await?;
    let n = sqlx::query("delete from fatores where usuario_id = $1").bind(usuario).execute(&mut **tx).await?;
    Ok(n.rows_affected() == 1)
}

pub async fn desliga(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Desligar>,
) -> Resposta<StatusCode> {
    exige_senha(&app, &s, c.senha).await?;
    let mut tx = app.tx(&s).await?;
    esquece_erros(&mut tx, &s).await?;
    let exigido: bool =
        sqlx::query_scalar("select exists (select 1 from fator_exigido where $1 = any (cargos))")
            .bind(s.cargo.nome())
            .fetch_one(&mut *tx)
            .await?;
    if exigido {
        return Err(Erro::conflito("fator_obrigatorio", "A clínica exige o segundo fator para o seu cargo."));
    }
    if let Err(e) = confere(&app, &mut tx, s.clinica.id, s.usuario, &c.codigo).await? {
        tx.commit().await?;
        return Err(e);
    }
    tira(&mut tx, s.usuario).await?;
    auditoria::registra(&mut tx, &s, "desligou_fator", "usuario", Some(s.usuario), None).await?;
    avisa_da_conta(&mut tx, s.usuario, "um_passo").await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Esquecer {
    /// Sem ele, esquece todos.
    id: Option<Uuid>,
}

pub async fn esquece(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(e): Corpo<Esquecer>,
) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let n = sqlx::query(
        "delete from aparelhos_confiaveis where usuario_id = $1 and ($2::uuid is null or id = $2)",
    )
    .bind(s.usuario)
    .bind(e.id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 && e.id.is_some() {
        return Err(Erro::NaoEncontrado);
    }
    if n > 0 {
        let detalhe = json!({ "aparelhos": n });
        auditoria::registra(&mut tx, &s, "esqueceu_aparelho", "usuario", Some(s.usuario), Some(detalhe))
            .await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "esquecidos": n })))
}

#[derive(Deserialize)]
pub struct Zerar {
    pin: String,
    motivo: String,
}

/// Perdeu o celular e os códigos de reserva. Quem zera responde por isso: PIN, motivo e histórico. Na próxima vez a
/// pessoa entra com a senha e, se a clínica exige, liga de novo.
pub async fn zera(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(z): Corpo<Zerar>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::GerenciarUsuarios)?;
    let motivo = z.motivo.trim().to_owned();
    if !(5..=200).contains(&motivo.chars().count()) {
        return Err(Erro::invalido("falta_motivo", "Escreva o motivo, de 5 a 200 letras."));
    }
    if id == s.usuario {
        return Err(Erro::conflito("proprio_acesso", "Peça a outra pessoa para zerar o seu."));
    }
    app.exige_pin(&s, &z.pin).await?;
    let mut tx = app.tx(&s).await?;
    tranca(&mut tx, &s).await?;
    let p = pega(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    cuida_do_acesso(&s, &p)?;
    if !tira(&mut tx, id).await? {
        return Err(Erro::conflito("fator_desligado", "Esta pessoa não tem segundo fator ligado."));
    }
    sqlx::query("delete from sessoes where usuario_id = $1").bind(id).execute(&mut *tx).await?;
    let detalhe = json!({ "motivo": motivo });
    auditoria::registra(&mut tx, &s, "zerou_fator", "usuario", Some(id), Some(detalhe)).await?;
    let chave = nucleo::novo_id().to_string();
    avisa_pessoa(&mut tx, id, "um_passo", &chave, json!({ "por": s.usuario }), 48).await?;
    publica(&mut tx, s.clinica.id, "sessao", id, 0).await?;
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, id).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn le_regra(tx: &mut Tx) -> Resposta<Json<Value>> {
    let (cargos, versao, sem): (Vec<String>, i32, i64) = sqlx::query_as(
        "select coalesce(x.cargos, '{}'), coalesce(x.versao, 0), \
                (select count(*) from usuarios u where u.ativo and u.cargo = any (x.cargos) and not exists \
                   (select 1 from fatores f where f.clinica_id = u.clinica_id and f.usuario_id = u.id and f.ligado_em is not null)) \
         from (select 1) um left join fator_exigido x on true",
    )
    .fetch_one(&mut **tx)
    .await?;
    Ok(Json(json!({ "cargos": cargos, "versao": versao, "faltam_ligar": sem })))
}

pub async fn regra(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarUsuarios)?;
    let mut tx = app.tx(&s).await?;
    let r = le_regra(&mut tx).await?;
    tx.commit().await?;
    Ok(r)
}

#[derive(Deserialize)]
pub struct Regra {
    cargos: Vec<Cargo>,
    versao: i32,
}

/// Vale na próxima entrada: quem está dentro termina a jornada, e na volta liga antes de abrir qualquer tela.
pub async fn muda_regra(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(mut r): Corpo<Regra>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarUsuarios)?;
    if s.cargo != Cargo::Gerencia {
        return Err(Erro::SemAcesso);
    }
    if !r.cargos.is_empty() {
        app.cofre()?;
    }
    r.cargos.sort_by_key(|c| c.nome());
    r.cargos.dedup();
    let cargos: Vec<&str> = r.cargos.iter().map(|c| c.nome()).collect();
    let mut tx = app.tx(&s).await?;
    let n = sqlx::query(
        "insert into fator_exigido as x (clinica_id, cargos) select $1, $2 where $3 = 0 or exists (select 1 from fator_exigido) \
         on conflict (clinica_id) do update set cargos = excluded.cargos, versao = x.versao + 1 where x.versao = $3",
    )
    .bind(s.clinica.id)
    .bind(&cargos)
    .bind(r.versao)
    .execute(&mut *tx)
    .await?;
    if n.rows_affected() == 0 {
        return Err(Erro::VersaoAntiga);
    }
    let detalhe = json!({ "cargos": cargos });
    auditoria::registra(&mut tx, &s, "exigiu_fator", "clinica", Some(s.clinica.id), Some(detalhe)).await?;
    let r = le_regra(&mut tx).await?;
    tx.commit().await?;
    Ok(r)
}
