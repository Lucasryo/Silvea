//! Senha e PIN de quem já entrou, e a conta de tentativas que vale também para a tela de entrar.

use axum::{extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao, auditoria,
    correio::{avisa_da_conta, avisa_pessoa},
    erro::{Caminho, Corpo},
    eventos::publica,
    senha::{self, exige_forte_de},
    sessao::Quem,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    equipe::{cuida_do_acesso, pega, tranca},
    fator::esquece_erros,
    prova,
    tentativas::{Achar, as_outras, da_conta, de_dentro, tenta},
};

pub use senha::SENHA_MAX;

/// Sessão roubada não pode servir para descobrir a senha tentando sem parar: a trava é a mesma da entrada.
pub async fn exige_senha(app: &App, s: &Sessao, senha: String) -> Resposta<String> {
    if senha.len() > SENHA_MAX {
        return Err(Erro::invalido("senha_errada", "A senha atual não confere."));
    }
    let chave = de_dentro(s.usuario);
    let p = tenta(app, s.clinica.id, &chave, &Achar::Id(s.usuario)).await?.ok_or(Erro::SemSessao)?;
    if !app.confere_dentro(senha, p.senha_hash.clone()).await? {
        return Err(Erro::invalido("senha_errada", "A senha atual não confere."));
    }
    Ok(p.senha_hash)
}

#[derive(Deserialize)]
pub struct NovoPin {
    senha: String,
    pin: String,
    /// Quem já tem PIN diz o de antes, ou prova que é ela em `/eu/prova`. O de
    /// antes também leva o certificado digital, que só abre com ele. Sem isto, o certificado trava.
    pin_antigo: Option<String>,
}

pub async fn pin(State(app): State<App>, Quem(s): Quem, Corpo(c): Corpo<NovoPin>) -> Resposta<StatusCode> {
    senha::exige_pin_novo(&c.pin)?;
    let atual = exige_senha(&app, &s, c.senha).await?;
    let levado = match &c.pin_antigo {
        Some(antigo) => {
            app.exige_pin(&s, antigo).await?;
            assinatura::certificados::leva_para_o_pin(&app, &s, antigo, &c.pin).await?
        }
        None => None,
    };
    let novo = senha::embaralha(c.pin).await?;
    let mut tx = app.tx(&s).await?;
    if c.pin_antigo.is_none() {
        prova::para_o_pin(&mut tx, &s).await?;
    }
    let n = sqlx::query(
        "with zera as (delete from entradas where chave = $4) \
         update usuarios set pin_hash = $2, pin_erros = 0, pin_preso_ate = null, versao = versao + 1 \
         where id = $1 and senha_hash = $3",
    )
    .bind(s.usuario)
    .bind(&novo)
    .bind(atual)
    .bind(de_dentro(s.usuario).as_slice())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Erro::VersaoAntiga);
    }
    if let Some(l) = levado {
        l.grava(&mut tx, &novo).await?;
    }
    auditoria::registra(&mut tx, &s, "trocou_pin", "usuario", Some(s.usuario), None).await?;
    // Com o PIN novo acaba o que esperava a prova, e o prontuário abre.
    publica(&mut tx, s.clinica.id, "sessao", s.usuario, 0).await?;
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, s.usuario).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct NovaSenha {
    atual: String,
    nova: String,
}

pub async fn senha(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<NovaSenha>,
) -> Resposta<StatusCode> {
    exige_forte_de(&c.nova, &[&s.email, &s.nome, &s.clinica.nome])?;
    if c.nova == c.atual {
        return Err(Erro::invalido("senha_igual", "A senha nova precisa ser diferente da atual."));
    }
    let atual = exige_senha(&app, &s, c.atual).await?;
    let nova = senha::embaralha(c.nova).await?;
    let mut tx = app.tx(&s).await?;
    // A senha com que a conta nasceu: trocá-la é o primeiro acesso. A que alguém deu depois continua avisando.
    let estreia: bool = sqlx::query_scalar(
        "select exists (select from senhas_provisorias p join usuarios u on u.clinica_id = p.clinica_id and u.id = p.usuario_id \
         where u.id = $1 and p.dada_em = u.criado_em)",
    )
    .bind(s.usuario)
    .fetch_one(&mut *tx)
    .await?;
    // Se a senha mudou enquanto a conta corria, esta troca não vale: quem trocou primeiro ganha.
    let n = sqlx::query(
        "with zera as (delete from entradas where chave = $4), \
              fora as (delete from sessoes where usuario_id = $1 and token_hash <> $5), \
              estranhos as (delete from aparelhos_confiaveis where usuario_id = $1), \
              propria as (delete from senhas_provisorias where usuario_id = $1) \
         update usuarios set senha_hash = $2, versao = versao + 1 where id = $1 and senha_hash = $3",
    )
    .bind(s.usuario)
    .bind(nova)
    .bind(atual)
    .bind(de_dentro(s.usuario).as_slice())
    .bind(s.resumo_token.as_slice())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Erro::VersaoAntiga);
    }
    auditoria::registra(&mut tx, &s, "trocou_senha", "usuario", Some(s.usuario), None).await?;
    if !estreia {
        avisa_da_conta(&mut tx, s.usuario, "senha_trocada").await?;
    }
    publica(&mut tx, s.clinica.id, "sessao", s.usuario, 0).await?;
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, s.usuario).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Conferir {
    pin: Option<String>,
    senha: Option<String>,
}

/// A tela travou sozinha e a mesma pessoa voltou. Só confere: a sessão é a de antes, e errar conta nas mesmas travas
/// de assinar e de entrar.
pub async fn confere(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Conferir>,
) -> Resposta<StatusCode> {
    match (c.pin, c.senha) {
        (Some(pin), None) => app.exige_pin(&s, &pin).await?,
        (None, Some(senha)) => {
            exige_senha(&app, &s, senha).await?;
            let mut tx = app.tx(&s).await?;
            esquece_erros(&mut tx, &s).await?;
            tx.commit().await?;
        }
        _ => return Err(Erro::invalido("pedido_invalido", "Mande o PIN ou a senha.")),
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Provisoria {
    senha: String,
    pin: String,
    motivo: String,
}

/// Esqueceu a senha. Quem cuida da equipe dá uma provisória, com PIN, motivo e histórico. A pessoa cai de todas as
/// telas, e o sistema pede que ela escolha a própria ao entrar. O PIN e o segundo fator dela continuam os mesmos, e é com eles que
/// quem assina diz depois que é ela: `prova.rs`.
pub async fn da_provisoria(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Provisoria>,
) -> Resposta<StatusCode> {
    s.exige(Permissao::GerenciarUsuarios)?;
    let motivo = c.motivo.trim().to_owned();
    if !(5..=200).contains(&motivo.chars().count()) {
        return Err(Erro::invalido("falta_motivo", "Escreva o motivo, de 5 a 200 letras."));
    }
    if id == s.usuario {
        return Err(Erro::conflito("proprio_acesso", "A sua você troca na sua conta."));
    }
    app.exige_pin(&s, &c.pin).await?;
    // A conta pesada da senha fica fora da transação, e quem é a pessoa se confere de novo lá dentro.
    exige_forte_de(&c.senha, &[&s.clinica.nome])?;
    let nova = senha::embaralha(c.senha.clone()).await?;
    let mut tx = app.tx(&s).await?;
    tranca(&mut tx, &s).await?;
    let p = pega(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    cuida_do_acesso(&s, &p)?;
    exige_forte_de(&c.senha, &[&p.email, &p.nome, &s.clinica.nome])?;
    // Quem ainda nem entrou não tem identidade a proteger: é a primeira senha, dada de novo.
    let nova_aqui: bool = sqlx::query_scalar(
        "select exists (select from senhas_provisorias where usuario_id = $1) and not exists (select from provas_pendentes where usuario_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let assina = p.tem_pin || !nova_aqui && p.permissoes().tem(Permissao::VerProntuario);
    sqlx::query(
        "with zera as (delete from entradas where conta = $4 or chave = any($6)), \
              fora as (delete from sessoes where usuario_id = $2), \
              passes as (delete from fator_passes where usuario_id = $2), \
              estranhos as (delete from aparelhos_confiaveis where usuario_id = $2), \
              marca as (insert into senhas_provisorias (clinica_id, usuario_id, dada_por) values ($1, $2, $5) \
                        on conflict (clinica_id, usuario_id) do update set dada_por = excluded.dada_por, dada_em = now()) \
         update usuarios set senha_hash = $3, versao = versao + 1 where id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(nova)
    .bind(da_conta(&p.email).as_slice())
    .bind(s.usuario)
    .bind(as_outras(&p.email, id))
    .execute(&mut *tx)
    .await?;
    if assina {
        prova::marca(&mut tx, s.clinica.id, id, s.usuario).await?;
    }
    let detalhe = serde_json::json!({ "motivo": motivo });
    auditoria::registra(&mut tx, &s, "deu_senha", "usuario", Some(id), Some(detalhe)).await?;
    let chave = nucleo::novo_id().to_string();
    avisa_pessoa(&mut tx, id, "senha_trocada", &chave, serde_json::json!({ "por": s.usuario }), 48).await?;
    publica(&mut tx, s.clinica.id, "sessao", id, 0).await?;
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, id).await;
    Ok(StatusCode::NO_CONTENT)
}
