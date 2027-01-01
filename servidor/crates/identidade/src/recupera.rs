//! Quem esqueceu a senha volta sozinho, pelo e-mail que confirmou. Quem trabalha sozinho não tem gerência a quem pedir.
//!
//! Aqui só se pede e se confere. Quem manda é o carteiro da plataforma, que tira da tabela `correio`.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, Method, StatusCode},
};
use nucleo::{
    App, Cargo, Erro, Resposta, auditoria,
    banco::Tx,
    clinica::DoEndereco,
    correio::{avisa_da_conta, avisa_pessoa, resume_codigo},
    erro::Corpo,
    eventos::publica,
    limites,
    senha::{self, SENHA_MAX, exige_forte_de},
    sessao::{Quem, exige_marca, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    fator::esquece_erros,
    senha::exige_senha,
    tentativas::{Achar, as_outras, da_conta, tenta},
};

/// Códigos errados até este código morrer. Outro se pede na hora.
const ERROS: i16 = 5;

/// Põe na fila, no máximo um por minuto e quatro por hora de cada tipo. O `where` do fim é a trava: sem ela, qualquer um
/// encheria a caixa de outra pessoa.
macro_rules! na_fila {
    ($de_quem:literal) => {
        concat!(
            "insert into correio as k (clinica_id, usuario_id, tipo, email) ",
            $de_quem,
            " on conflict (clinica_id, usuario_id, tipo) do update set email = excluded.email, situacao = 'espera', \
                tentativas = 0, proxima_em = now(), pedido_em = now(), \
                pedidos = case when k.desde < now() - interval '1 hour' then 1 else k.pedidos + 1 end, \
                desde = case when k.desde < now() - interval '1 hour' then now() else k.desde end \
              where k.pedido_em < now() - interval '1 minute' and (k.desde < now() - interval '1 hour' or k.pedidos < 4)"
        )
    };
}

#[derive(Deserialize)]
pub struct Esqueci {
    email: String,
}

/// `POST /entrar/esqueci`: sempre 204, exista ou não o e-mail, esteja ou não confirmado. O caminho é o mesmo comando
/// nos dois casos, para o tempo também não contar.
pub async fn esqueci(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(e): Corpo<Esqueci>,
) -> Resposta<StatusCode> {
    exige_marca(&Method::POST, &h)?;
    let email = e.email.trim().to_lowercase();
    if email.len() > 200 {
        return Err(Erro::invalido("pedido_invalido", "E-mail longo demais."));
    }
    // A mesma trava da entrada, com a rede no lugar da pessoa: cinco pedidos seguidos e espera um minuto.
    let rede = limites::rede(&h).unwrap_or_else(|| "sem rede".into());
    tenta(&app, c.id, &resume(&format!("esqueci {rede}")), &Achar::Email(email.clone())).await?;
    let mut tx = app.tx_da_clinica(c.id).await?;
    if app.correio_ligado(&mut tx).await? {
        sqlx::query(na_fila!(
            "select u.clinica_id, u.id, 'senha', u.email from usuarios u \
             join emails_confirmados c on c.clinica_id = u.clinica_id and c.usuario_id = u.id and c.email = u.email \
             where u.email = $1 and u.ativo"
        ))
        .bind(&email)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Nova {
    token: String,
    nova: String,
}

fn link_vencido() -> Erro {
    Erro::invalido("link_vencido", "Este link já serviu ou passou do tempo. Peça outro.")
}

/// De quem é o link. Fica preso até a transação acabar: dois toques trocam a senha uma vez só.
async fn de_quem(tx: &mut Tx, resumo: &[u8; 32]) -> Resposta<(Uuid, String, String)> {
    sqlx::query_as(
        "select u.id, u.email, u.nome from correio k \
         join usuarios u on u.clinica_id = k.clinica_id and u.id = k.usuario_id and u.ativo and u.email = k.email \
         where k.tipo = 'senha' and k.resumo = $1 and k.expira_em > now() for update of k",
    )
    .bind(resumo.as_slice())
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(link_vencido)
}

/// `POST /entrar/nova-senha`: troca a senha com o link que chegou. Não entra: a tela entra em seguida pela porta de
/// sempre, e o segundo fator continua sendo pedido. A pessoa cai de toda tela e de todo aparelho de confiança.
pub async fn nova_senha(
    State(app): State<App>,
    DoEndereco(c): DoEndereco,
    h: HeaderMap,
    Corpo(e): Corpo<Nova>,
) -> Resposta<Json<Value>> {
    exige_marca(&Method::POST, &h)?;
    if e.token.len() != 64 || e.nova.len() > SENHA_MAX {
        return Err(link_vencido());
    }
    let resumo = resume(&e.token);
    // Link que não vale não paga a conta pesada da senha, e senha fraca não gasta o link.
    let mut tx = app.tx_da_clinica(c.id).await?;
    let (_, email, nome) = de_quem(&mut tx, &resumo).await?;
    tx.commit().await?;
    exige_forte_de(&e.nova, &[&email, &nome, &c.nome])?;
    let nova = senha::embaralha(e.nova).await?;

    let mut tx = app.tx_da_clinica(c.id).await?;
    let (id, email, _) = de_quem(&mut tx, &resumo).await?;
    sqlx::query(
        "with gasto as (update correio set resumo = null, expira_em = null, situacao = 'saiu' \
                        where usuario_id = $1 and tipo = 'senha'), \
              zera as (delete from entradas where conta = $3 or chave = any($4)), \
              provou as (delete from provas_pendentes p using emails_confirmados k where p.usuario_id = $1 \
                           and k.usuario_id = p.usuario_id and k.email = $5 and k.confirmado_em < p.desde), \
              fora as (delete from sessoes where usuario_id = $1), \
              passes as (delete from fator_passes where usuario_id = $1), \
              estranhos as (delete from aparelhos_confiaveis where usuario_id = $1), \
              propria as (delete from senhas_provisorias where usuario_id = $1) \
         update usuarios set senha_hash = $2, versao = versao + 1 where id = $1",
    )
    .bind(id)
    .bind(nova)
    .bind(da_conta(&email).as_slice())
    .bind(as_outras(&email, id))
    .bind(&email)
    .execute(&mut *tx)
    .await?;
    auditoria::registra_de(&mut tx, c.id, Some(id), "recuperou_senha", "usuario", Some(id), None).await?;
    avisa_da_conta(&mut tx, id, "senha_trocada").await?;
    publica(&mut tx, c.id, "sessao", id, 0).await?;
    tx.commit().await?;
    app.esquece_pessoa(c.id, id).await;
    Ok(Json(json!({ "email": email })))
}

/// `POST /eu/email/codigo`: manda os seis números que confirmam o e-mail da conta.
pub async fn codigo(State(app): State<App>, Quem(s): Quem) -> Resposta<StatusCode> {
    let mut tx = app.tx(&s).await?;
    if !app.correio_ligado(&mut tx).await? {
        return Err(Erro::conflito("correio_desligado", "A Silvea ainda não manda e-mail por aqui."));
    }
    let foi = sqlx::query(na_fila!("select clinica_id, id, 'confirma', email from usuarios where id = $1"))
        .bind(s.usuario)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if foi == 0 {
        let segundos: i64 = sqlx::query_scalar(
            "select greatest(1, ceil(extract(epoch from case when pedidos >= 4 and desde >= now() - interval '1 hour' \
               then desde + interval '1 hour' else pedido_em + interval '1 minute' end - now())))::bigint \
             from correio where usuario_id = $1 and tipo = 'confirma'",
        )
        .bind(s.usuario)
        .fetch_one(&mut *tx)
        .await?;
        return Err(Erro::MuitasTentativas { segundos });
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Confirmar {
    codigo: String,
    senha: String,
}

#[derive(sqlx::FromRow)]
struct Esperado {
    email: String,
    resumo: Vec<u8>,
    erros: i16,
}

/// Os seis números que chegaram, contra o que se espera. Devolve o endereço. Quando volta `Ok(Err(_))`, quem chamou
/// precisa fechar a transação antes de responder, senão o erro não conta.
pub async fn confere_codigo(tx: &mut Tx, usuario: Uuid, codigo: &str) -> Resposta<Result<String, Erro>> {
    let vencido = || Erro::invalido("codigo_vencido", "Este código não vale mais. Peça outro.");
    let digitado: String = codigo.chars().filter(char::is_ascii_digit).collect();
    // O erro conta antes de comparar: vários palpites juntos não passam pela trava.
    let e: Option<Esperado> = sqlx::query_as(
        "update correio k set erros = k.erros + 1 from usuarios u \
         where k.usuario_id = $1 and k.tipo = 'confirma' and k.expira_em > now() and k.erros < $2 \
           and u.clinica_id = k.clinica_id and u.id = k.usuario_id and u.email = k.email \
         returning k.email, k.resumo, k.erros",
    )
    .bind(usuario)
    .bind(ERROS)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(e) = e else { return Ok(Err(vencido())) };
    if resume_codigo(usuario, &digitado).as_slice() != e.resumo {
        return Ok(Err(if e.erros >= ERROS {
            vencido()
        } else {
            Erro::invalido("codigo_errado", "O código não confere. Olhe a última mensagem que chegou.")
        }));
    }
    Ok(Ok(e.email))
}

/// `POST /eu/email/confirmar`: os seis números e a senha de hoje. A senha é porque o e-mail confirmado passa a abrir a
/// conta: numa tela esquecida aberta, só o código não basta.
pub async fn confirma(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Confirmar>,
) -> Resposta<StatusCode> {
    exige_senha(&app, &s, c.senha).await?;
    let mut tx = app.tx(&s).await?;
    esquece_erros(&mut tx, &s).await?;
    let email = match confere_codigo(&mut tx, s.usuario, &c.codigo).await? {
        Ok(e) => e,
        Err(e) => {
            // O erro só conta se a transação fechar.
            tx.commit().await?;
            return Err(e);
        }
    };
    let primeira: bool = sqlx::query_scalar(
        "select not exists (select from emails_confirmados k where k.usuario_id = u.id) from usuarios u where u.id = $1",
    )
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "with gasto as (update correio set resumo = null, expira_em = null, situacao = 'saiu' \
                        where usuario_id = $2 and tipo = 'confirma') \
         insert into emails_confirmados (clinica_id, usuario_id, email) values ($1, $2, $3) \
         on conflict (clinica_id, usuario_id) do update set email = excluded.email, \
           confirmado_em = case when emails_confirmados.email = excluded.email then emails_confirmados.confirmado_em else now() end",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(&email)
    .execute(&mut *tx)
    .await?;
    auditoria::registra(&mut tx, &s, "confirmou_email", "usuario", Some(s.usuario), None).await?;
    // As boas-vindas esperam a prova do endereço: antes dela, qualquer um escreveria o e-mail de outra pessoa.
    if primeira && s.cargo == Cargo::Gerencia {
        let chave = s.usuario.to_string();
        avisa_pessoa(&mut tx, s.usuario, "boas_vindas", &chave, json!({}), 48).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct PeloLink {
    token: String,
}

/// `POST /eu/email/link`: o link das mensagens de quem abriu a clínica. Quem está dentro e tocou nele provou que lê
/// aquela caixa. Sem a sessão da própria pessoa não serve: a mensagem que caiu no endereço errado não abre nada.
pub async fn pelo_link(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<PeloLink>,
) -> Resposta<StatusCode> {
    if c.token.len() != 64 {
        return Err(link_vencido());
    }
    let mut tx = app.tx(&s).await?;
    let email: Option<String> = sqlx::query_scalar(
        "select u.email from emails_links l \
         join usuarios u on u.clinica_id = l.clinica_id and u.id = l.usuario_id and u.ativo and u.email = l.email \
         where l.usuario_id = $1 and l.resumo = $2 and l.expira_em > now()",
    )
    .bind(s.usuario)
    .bind(resume(&c.token).as_slice())
    .fetch_optional(&mut *tx)
    .await?;
    let email = email.ok_or_else(link_vencido)?;
    sqlx::query(
        "with gastos as (delete from emails_links where usuario_id = $2) \
         insert into emails_confirmados (clinica_id, usuario_id, email) values ($1, $2, $3) \
         on conflict (clinica_id, usuario_id) do update set email = excluded.email, \
           confirmado_em = case when emails_confirmados.email = excluded.email then emails_confirmados.confirmado_em else now() end",
    )
    .bind(s.clinica.id)
    .bind(s.usuario)
    .bind(&email)
    .execute(&mut *tx)
    .await?;
    auditoria::registra(&mut tx, &s, "confirmou_email", "usuario", Some(s.usuario), None).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
