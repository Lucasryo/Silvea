//! Senha e PIN de quem já entrou, e a conta de tentativas que vale também para a tela de entrar.

use axum::{extract::State, http::StatusCode};
use nucleo::{
    App, Cargo, Erro, Permissao, Resposta, Sessao, auditoria,
    erro::{Caminho, Corpo},
    eventos::publica,
    senha,
    sessao::{Quem, resume},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    equipe::{pega, tranca},
    fator::esquece_erros,
};

pub const SENHA_MAX: usize = 200;
const SENHA_MIN: usize = 10;
/// Erros seguidos até prender, e por quanto tempo.
const ERROS: i16 = 5;
const PRESA_SEG: i32 = 60;

/// Conta a tentativa e traz a pessoa, se ela existir. A conta vem antes da senha: várias tentativas mandadas
/// juntas não passam pela trava. E vale para qualquer e-mail: preso ou não, a resposta não conta quem tem
/// cadastro. Quem acerta apaga a marca.
pub async fn tenta(app: &App, clinica: Uuid, chave: &[u8; 32], achar: &Achar) -> Resposta<Option<Pessoa>> {
    let (email, id) = match achar {
        Achar::Email(e) => (Some(e.as_str()), None),
        Achar::Id(i) => (None, Some(*i)),
    };
    let mut tx = app.tx_da_clinica(clinica).await?;
    let l: Tentativa = sqlx::query_as(
        "with t as ( \
           insert into entradas as e (clinica_id, chave) values ($1, $2) \
           on conflict (clinica_id, chave) do update set em = now(), \
             erros = case when e.presa_ate is not null or e.em < now() - interval '15 minutes' then 1 \
                          else e.erros + 1 end, \
             presa_ate = case when e.presa_ate is null and e.em >= now() - interval '15 minutes' \
                                and e.erros + 1 >= $3 then now() + make_interval(secs => $4) end \
           where e.presa_ate is null or e.presa_ate <= now() returning 1), \
         limpa as ( \
           delete from entradas where (clinica_id, chave) in ( \
             select clinica_id, chave from entradas where em < now() - interval '1 day' and chave <> $2 \
             limit 20 for update skip locked)) \
         select exists (select 1 from t) as pode, u.id, u.senha_hash, f.ligado_em is not null as fator, \
                coalesce(u.cargo = any (x.cargos), false) as exigido \
         from (select 1) um left join usuarios u on (u.email = $5 or u.id = $6) and u.ativo \
         left join fatores f on f.clinica_id = u.clinica_id and f.usuario_id = u.id \
         left join fator_exigido x on x.clinica_id = u.clinica_id",
    )
    .bind(clinica)
    .bind(chave.as_slice())
    .bind(ERROS)
    .bind(f64::from(PRESA_SEG))
    .bind(email)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if !l.pode {
        let segundos: Option<i64> = sqlx::query_scalar(
            "select greatest(1, ceil(extract(epoch from presa_ate - now())))::bigint from entradas where chave = $1",
        )
        .bind(chave.as_slice())
        .fetch_optional(&mut *tx)
        .await?
        .flatten();
        return Err(Erro::MuitasTentativas { segundos: segundos.unwrap_or(1) });
    }
    // Devolve a conexão antes da conta pesada da senha: na fila das 8h ela faria falta.
    tx.commit().await?;
    let (fator, exigido) = (l.fator, l.exigido);
    Ok(l.id.zip(l.senha_hash).map(|(id, senha_hash)| Pessoa { id, senha_hash, fator, exigido }))
}

#[derive(sqlx::FromRow)]
struct Tentativa {
    pode: bool,
    id: Option<Uuid>,
    senha_hash: Option<String>,
    fator: bool,
    exigido: bool,
}

pub enum Achar {
    Email(String),
    Id(Uuid),
}

pub struct Pessoa {
    pub id: Uuid,
    pub senha_hash: String,
    /// Já ligou o segundo fator.
    pub fator: bool,
    /// A clínica exige do cargo dela.
    pub exigido: bool,
}

/// Sessão roubada não pode servir para descobrir a senha tentando sem parar: a trava é a mesma da entrada.
pub async fn exige_senha(app: &App, s: &Sessao, senha: String) -> Resposta<String> {
    if senha.len() > SENHA_MAX {
        return Err(Erro::invalido("senha_errada", "A senha atual não confere."));
    }
    let chave = resume(&s.email);
    let p = tenta(app, s.clinica.id, &chave, &Achar::Id(s.usuario)).await?.ok_or(Erro::SemSessao)?;
    if !app.confere_dentro(senha, p.senha_hash.clone()).await? {
        return Err(Erro::invalido("senha_errada", "A senha atual não confere."));
    }
    Ok(p.senha_hash)
}

/// # Errors
/// `senha_fraca` quando é curta, longa demais ou igual ao e-mail.
pub fn exige_forte(senha: &str, email: &str) -> Resposta<()> {
    let n = senha.chars().count();
    if n < SENHA_MIN || senha.len() > SENHA_MAX {
        return Err(Erro::invalido(
            "senha_fraca",
            format!("Use uma senha com pelo menos {SENHA_MIN} letras."),
        ));
    }
    if senha.eq_ignore_ascii_case(email) || senha.chars().all(|c| senha.starts_with(c)) {
        return Err(Erro::invalido("senha_fraca", "Esta senha é fácil demais. Tente uma frase curta."));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct NovoPin {
    senha: String,
    pin: String,
    /// Leva junto o certificado digital, que só abre com ele. Sem isto, o certificado trava.
    pin_antigo: Option<String>,
}

pub async fn pin(State(app): State<App>, Quem(s): Quem, Corpo(c): Corpo<NovoPin>) -> Resposta<StatusCode> {
    if !(4..=6).contains(&c.pin.len()) || !c.pin.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Erro::invalido("pin_invalido", "O PIN tem de 4 a 6 números."));
    }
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
    let n = sqlx::query(
        "with zera as (delete from entradas where chave = $4) \
         update usuarios set pin_hash = $2, pin_erros = 0, pin_preso_ate = null, versao = versao + 1 \
         where id = $1 and senha_hash = $3",
    )
    .bind(s.usuario)
    .bind(&novo)
    .bind(atual)
    .bind(resume(&s.email).as_slice())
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
    tx.commit().await?;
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
    exige_forte(&c.nova, &s.email)?;
    if c.nova == c.atual {
        return Err(Erro::invalido("senha_igual", "A senha nova precisa ser diferente da atual."));
    }
    let atual = exige_senha(&app, &s, c.atual).await?;
    let nova = senha::embaralha(c.nova).await?;
    let mut tx = app.tx(&s).await?;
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
    .bind(resume(&s.email).as_slice())
    .bind(s.resumo_token.as_slice())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(Erro::VersaoAntiga);
    }
    auditoria::registra(&mut tx, &s, "trocou_senha", "usuario", Some(s.usuario), None).await?;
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
/// telas, e o sistema pede que ela escolha a própria ao entrar. O PIN e o segundo fator dela continuam os mesmos.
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
    exige_forte(&c.senha, "")?;
    let nova = senha::embaralha(c.senha.clone()).await?;
    let mut tx = app.tx(&s).await?;
    tranca(&mut tx, &s).await?;
    let p = pega(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    if s.cargo != Cargo::Gerencia && p.manda() {
        return Err(Erro::SemAcesso);
    }
    exige_forte(&c.senha, &p.email)?;
    sqlx::query(
        "with zera as (delete from entradas where chave = $4), \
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
    .bind(resume(&p.email).as_slice())
    .bind(s.usuario)
    .execute(&mut *tx)
    .await?;
    let detalhe = serde_json::json!({ "motivo": motivo });
    auditoria::registra(&mut tx, &s, "deu_senha", "usuario", Some(id), Some(detalhe)).await?;
    publica(&mut tx, s.clinica.id, "sessao", id, 0).await?;
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, id).await;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn senha_facil_nao_passa() {
        assert!(exige_forte("curta", "a@b").is_err());
        assert!(exige_forte("aaaaaaaaaaaa", "a@b").is_err());
        assert!(exige_forte("Pessoa@lumiar.exemplo", "pessoa@lumiar.exemplo").is_err());
        assert!(exige_forte("café com pão", "a@b").is_ok());
    }
}
