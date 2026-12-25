//! Senha e PIN com Argon2id. É pesado de propósito, então corre fora das linhas que atendem pedidos e com
//! vaga contada. São duas filas: a de quem está entrando, que enche às 8h, e a de quem já está dentro e
//! assina ou troca a senha. Uma não espera pela outra.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    },
    time::Instant,
};

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{App, Erro, Resposta, Sessao, erro::espera_de_gente, fator::PRESAS};

/// Mínimo recomendado pela OWASP para Argon2id: 19 MiB, 2 voltas, 1 linha.
fn argon() -> Resposta<Argon2<'static>> {
    let p = Params::new(19 * 1024, 2, 1, None).map_err(|e| Erro::Interno(e.to_string()))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, p))
}

pub const SENHA_MAX: usize = 200;
const SENHA_MIN: usize = 10;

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

/// # Errors
/// `pin_invalido` quando não são de 4 a 6 números.
pub fn exige_pin_novo(pin: &str) -> Resposta<()> {
    if (4..=6).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit()) {
        Ok(())
    } else {
        Err(Erro::invalido("pin_invalido", "O PIN tem de 4 a 6 números."))
    }
}

/// Quanto a fila de entrar pode demorar para esvaziar. Passou disso, melhor pedir que volte do que segurar.
const FILA_SEGUNDOS: u64 = 10;

pub(crate) struct Filas {
    contas: usize,
    /// Metade dos núcleos para quem está entrando, a outra metade continua atendendo.
    entrada: Arc<Semaphore>,
    /// Uma vaga só de quem já está dentro: assinar às 8h não espera 1200 entradas.
    dentro: Arc<Semaphore>,
    /// Quem passou da fila e já pode usar o banco. Um pouco mais que as contas, para nunca faltar trabalho.
    passagem: Semaphore,
    fila: AtomicUsize,
    /// Quanto dura uma conta, em microssegundos, medido aqui mesmo.
    demora: AtomicU64,
}

impl Default for Filas {
    fn default() -> Self {
        let contas = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
        Self {
            contas,
            entrada: Arc::new(Semaphore::new(contas)),
            dentro: Arc::new(Semaphore::new(1)),
            passagem: Semaphore::new(contas * 3),
            fila: AtomicUsize::new(0),
            demora: AtomicU64::new(40_000),
        }
    }
}

impl Filas {
    pub(crate) fn entrando(&self) -> usize {
        self.fila.load(Relaxed)
    }
    /// Tempo até a fila de agora esvaziar.
    fn segundos(&self, fila: usize) -> u64 {
        let micros = (fila as u64).saturating_mul(self.demora.load(Relaxed)) / self.contas as u64;
        micros.div_ceil(1_000_000)
    }
}

/// Lugar na fila de entrar. Largou, a próxima pessoa anda.
pub struct Lugar<'a> {
    filas: &'a Filas,
    _passagem: Option<tokio::sync::SemaphorePermit<'a>>,
}

impl Drop for Lugar<'_> {
    fn drop(&mut self) {
        self.filas.fila.fetch_sub(1, Relaxed);
    }
}

/// A vaga vai junto com a conta. Se a pessoa desistir no meio, a conta continua até o fim, e a vaga só volta
/// quando ela acaba: abrir e fechar conexão não serve para empilhar conta pesada.
async fn fora<T: Send + 'static>(
    vaga: OwnedSemaphorePermit,
    f: impl FnOnce() -> Resposta<T> + Send + 'static,
) -> Resposta<T> {
    tokio::task::spawn_blocking(move || {
        let r = f();
        drop(vaga);
        r
    })
    .await
    .map_err(|e| Erro::Interno(e.to_string()))?
}

fn compara(texto: &str, guardado: Option<&str>) -> Resposta<bool> {
    let Some(g) = guardado else {
        // Pessoa que não existe gasta o mesmo tempo: a demora não conta quem tem cadastro.
        let _ = argon()?.hash_password(texto.as_bytes());
        return Ok(false);
    };
    let h = PasswordHash::new(g).map_err(|e| Erro::Interno(e.to_string()))?;
    Ok(argon()?.verify_password(texto.as_bytes(), &h).is_ok())
}

/// Fila própria das funções soltas, que não têm `App` à mão.
static AVULSA: std::sync::LazyLock<Arc<Semaphore>> = std::sync::LazyLock::new(|| Arc::new(Semaphore::new(1)));

async fn vaga(s: &Arc<Semaphore>) -> Resposta<OwnedSemaphorePermit> {
    s.clone().acquire_owned().await.map_err(|e| Erro::Interno(e.to_string()))
}

/// # Errors
/// Falha interna do Argon2.
pub async fn embaralha(texto: String) -> Resposta<String> {
    fora(vaga(&AVULSA).await?, move || {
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
    fora(vaga(&AVULSA).await?, move || compara(&texto, guardado.as_deref())).await
}

impl App {
    /// Entra na fila de quem está chegando. Chame antes de tocar no banco: quem espera aqui não segura nada.
    ///
    /// # Errors
    /// `FilaCheia`, com o tempo para voltar, quando a fila passa do que dá para atender logo.
    pub async fn lugar_para_entrar(&self) -> Resposta<Lugar<'_>> {
        let filas = &self.limites.senha;
        let n = filas.fila.fetch_add(1, Relaxed) + 1;
        let mut lugar = Lugar { filas, _passagem: None };
        let segundos = filas.segundos(n);
        if segundos > FILA_SEGUNDOS {
            // Espalha a volta: se todos voltassem no mesmo segundo, seriam recusados de novo.
            let mut b = [0u8; 2];
            let _ = getrandom::fill(&mut b);
            let sorteio = u64::from(u16::from_le_bytes(b)) % (segundos + 1);
            return Err(Erro::FilaCheia {
                segundos: i64::try_from(segundos / 2 + sorteio + 1).unwrap_or(10),
            });
        }
        lugar._passagem = Some(filas.passagem.acquire().await.map_err(|e| Erro::Interno(e.to_string()))?);
        Ok(lugar)
    }

    /// Confere a senha de quem está entrando.
    ///
    /// # Errors
    /// Falha interna do Argon2. Senha errada é `Ok(false)`.
    pub async fn confere_entrada(
        &self,
        _lugar: &Lugar<'_>,
        texto: String,
        guardado: Option<String>,
    ) -> Resposta<bool> {
        let filas = &self.limites.senha;
        let vaga = vaga(&filas.entrada).await?;
        let comeco = Instant::now();
        let r = fora(vaga, move || compara(&texto, guardado.as_deref())).await;
        let durou = u64::try_from(comeco.elapsed().as_micros()).unwrap_or(40_000);
        let antes = filas.demora.load(Relaxed);
        filas.demora.store((antes * 7 + durou) / 8, Relaxed);
        r
    }

    /// Confere senha ou PIN de quem já está dentro, na fila separada.
    ///
    /// # Errors
    /// Falha interna do Argon2. Senha errada é `Ok(false)`.
    pub async fn confere_dentro(&self, texto: String, guardado: String) -> Resposta<bool> {
        fora(vaga(&self.limites.senha.dentro).await?, move || compara(&texto, Some(&guardado))).await
    }

    /// Confere o PIN de quem está na tela, antes do que não tem volta. Chame fora de transação aberta.
    /// Cinco erros seguidos prendem o PIN por cinco minutos. Prendeu de novo sem um acerto no meio, a espera cresce como
    /// a do segundo fator. Trocar o PIN, com a própria senha, também solta.
    ///
    /// # Errors
    /// `sem_pin`, `pin_errado` ou `MuitasTentativas`.
    pub async fn exige_pin(&self, s: &Sessao, pin: &str) -> Resposta<()> {
        // A tentativa é contada antes da conta. Se fosse depois, cem PINs mandados juntos passariam todos
        // pela trava antes de o primeiro erro ser anotado.
        let mut tx = self.tx(s).await?;
        // `pin_erros` guarda os erros desde o último acerto: a cada cinco, prende. Depois da quarta vez ele dá a volta na
        // última faixa, para não crescer sem fim.
        let guardado: Option<(Option<String>, Option<i64>)> = sqlx::query_as(
            "update usuarios set \
               pin_preso_ate = case when pin_erros % 5 = 4 \
                 then now() + make_interval(secs => ($2::bigint[])[least(pin_erros / 5, 3) + 1]) end, \
               pin_erros = case when pin_erros >= 20 then 16 else pin_erros + 1 end \
             where id = $1 and (pin_preso_ate is null or pin_preso_ate <= now()) \
             returning pin_hash, extract(epoch from pin_preso_ate - now())::bigint",
        )
        .bind(s.usuario)
        .bind(PRESAS)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((guardado, prendeu)) = guardado else {
            let segundos: i64 = sqlx::query_scalar(
                "select greatest(1, ceil(extract(epoch from pin_preso_ate - now())))::bigint \
                 from usuarios where id = $1",
            )
            .bind(s.usuario)
            .fetch_optional(&mut *tx)
            .await?
            .flatten()
            .unwrap_or(1);
            tx.commit().await?;
            return Err(Erro::MuitasTentativas { segundos });
        };
        // Sem PIN criado não há o que contar: sair sem fechar a transação desfaz a marca.
        let guardado = guardado.ok_or_else(|| Erro::invalido("sem_pin", "Crie seu PIN antes de assinar."))?;
        tx.commit().await?;
        if pin.len() > 6 || !self.confere_dentro(pin.to_owned(), guardado).await? {
            return Err(Erro::invalido(
                "pin_errado",
                prendeu.map_or_else(
                    || "O PIN não confere.".to_owned(),
                    |s| {
                        let espera = espera_de_gente(s);
                        format!("O PIN não confere. Foram cinco erros: espere {espera}, ou troque o PIN na sua conta, com a sua senha.")
                    },
                ),
            ));
        }
        let mut tx = self.tx(s).await?;
        sqlx::query("update usuarios set pin_erros = 0, pin_preso_ate = null where id = $1")
            .bind(s.usuario)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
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

    #[test]
    fn senha_facil_nao_passa() {
        assert!(exige_forte("curta", "a@b").is_err());
        assert!(exige_forte("aaaaaaaaaaaa", "a@b").is_err());
        assert!(exige_forte("Pessoa@lumiar.exemplo", "pessoa@lumiar.exemplo").is_err());
        assert!(exige_forte("café com pão", "a@b").is_ok());
    }
}
