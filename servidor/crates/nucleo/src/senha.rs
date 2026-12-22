//! Senha e PIN com Argon2id. É pesado de propósito, então corre fora das linhas que atendem pedidos e com
//! vaga contada: 1200 pessoas entrando às 8h fazem fila aqui, sem travar quem já está dentro.

use std::sync::LazyLock;

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use tokio::sync::Semaphore;

use crate::{App, Erro, Resposta, Sessao};

/// Mínimo recomendado pela OWASP para Argon2id: 19 MiB, 2 voltas, 1 linha.
fn argon() -> Resposta<Argon2<'static>> {
    let p = Params::new(19 * 1024, 2, 1, None).map_err(|e| Erro::Interno(e.to_string()))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, p))
}

/// Metade dos núcleos para senha, a outra metade continua atendendo.
static VAGAS: LazyLock<Semaphore> = LazyLock::new(|| {
    Semaphore::new(std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1)))
});

async fn fora<T: Send + 'static>(f: impl FnOnce() -> Resposta<T> + Send + 'static) -> Resposta<T> {
    let vaga = VAGAS.acquire().await.map_err(|e| Erro::Interno(e.to_string()))?;
    let r = tokio::task::spawn_blocking(f).await.map_err(|e| Erro::Interno(e.to_string()))?;
    drop(vaga);
    r
}

/// # Errors
/// Falha interna do Argon2.
pub async fn embaralha(texto: String) -> Resposta<String> {
    fora(move || {
        argon()?
            .hash_password(texto.as_bytes())
            .map(|h| h.to_string())
            .map_err(|e| Erro::Interno(e.to_string()))
    })
    .await
}

/// # Errors
/// Falha interna do Argon2. Senha errada é `Ok(false)`.
pub async fn confere(texto: String, guardado: Option<String>) -> Resposta<bool> {
    fora(move || {
        let Some(g) = guardado else {
            // Pessoa que não existe gasta o mesmo tempo: a demora não conta quem tem cadastro.
            let _ = argon()?.hash_password(texto.as_bytes());
            return Ok(false);
        };
        let h = PasswordHash::new(&g).map_err(|e| Erro::Interno(e.to_string()))?;
        Ok(argon()?.verify_password(texto.as_bytes(), &h).is_ok())
    })
    .await
}

impl App {
    /// Confere o PIN de quem está na tela, antes do que não tem volta. Chame fora de transação aberta.
    /// Cinco erros seguidos prendem o PIN por cinco minutos.
    ///
    /// # Errors
    /// `sem_pin`, `pin_errado` ou `MuitasTentativas`.
    pub async fn exige_pin(&self, s: &Sessao, pin: &str) -> Resposta<()> {
        let mut tx = self.tx(s).await?;
        let (guardado, falta): (Option<String>, i64) = sqlx::query_as(
            "select pin_hash, greatest(0, ceil(extract(epoch from pin_preso_ate - now())))::bigint \
             from usuarios where id = $1",
        )
        .bind(s.usuario)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        if falta > 0 {
            return Err(Erro::MuitasTentativas { segundos: falta });
        }
        let guardado = guardado.ok_or_else(|| Erro::invalido("sem_pin", "Crie seu PIN antes de assinar."))?;
        let certo = pin.len() <= 6 && confere(pin.to_owned(), Some(guardado)).await?;
        let mut tx = self.tx(s).await?;
        sqlx::query(
            "update usuarios set \
               pin_preso_ate = case when not $2 and pin_erros >= 4 then now() + interval '5 minutes' end, \
               pin_erros = case when $2 or pin_erros >= 4 then 0 else pin_erros + 1 end \
             where id = $1 and (not $2 or pin_erros > 0)",
        )
        .bind(s.usuario)
        .bind(certo)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        if certo { Ok(()) } else { Err(Erro::invalido("pin_errado", "O PIN não confere.")) }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[tokio::test]
    async fn confere_certa_errada_e_ausente() {
        let h = embaralha("uma senha boa".into()).await.unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(confere("uma senha boa".into(), Some(h.clone())).await.unwrap());
        assert!(!confere("outra".into(), Some(h)).await.unwrap());
        assert!(!confere("outra".into(), None).await.unwrap());
    }
}
