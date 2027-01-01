//! Quantas vezes se errou a senha, por lugar. A espera cresce a cada vez que se tranca de novo.

use uuid::Uuid;

use crate::{Erro, Resposta, banco::Tx, sessao::resume};

/// Erros seguidos até prender, quanto dura cada vez, em segundos, e em quantos minutos eles somam.
pub type Regra = (i16, &'static [i64], i32);
pub const SENHA: Regra = (5, &[60, 300, 900, 3600], 15);

/// A linha de quem já está dentro: uma sessão esquecida aberta não tranca a entrada, nem o contrário.
#[must_use]
pub fn de_dentro(usuario: Uuid) -> [u8; 32] {
    resume(&format!("dentro {usuario}"))
}

/// Conta uma tentativa, e diz se foi a que trancou. A conta vem antes da senha: várias mandadas juntas não passam pela trava.
///
/// # Errors
/// `MuitasTentativas` enquanto está trancado.
pub async fn soma(
    tx: &mut Tx,
    clinica: Uuid,
    chave: &[u8; 32],
    conta: Option<&[u8; 32]>,
    (erros, esperas, janela): Regra,
) -> Resposta<bool> {
    let trancou: Option<bool> = sqlx::query_scalar(
        "insert into entradas as e (clinica_id, chave, conta) values ($1, $2, $3) \
         on conflict (clinica_id, chave) do update set em = now(), conta = excluded.conta, \
           erros = case when e.presa_ate is not null or e.em < now() - make_interval(mins => $6) then 1 else e.erros + 1 end, \
           presa_ate = case when e.presa_ate is null and e.em >= now() - make_interval(mins => $6) and e.erros + 1 >= $4 \
             then now() + make_interval(secs => ($5::bigint[])[least(e.trancas + 1, cardinality($5))]) end, \
           trancas = case when e.em < now() - interval '1 day' then 0 \
             when e.presa_ate is null and e.em >= now() - make_interval(mins => $6) and e.erros + 1 >= $4 \
             then least(e.trancas + 1, 100) else e.trancas end \
         where e.presa_ate is null or e.presa_ate <= now() returning presa_ate is not null",
    )
    .bind(clinica)
    .bind(chave.as_slice())
    .bind(conta.map(<[u8; 32]>::as_slice))
    .bind(erros)
    .bind(esperas)
    .bind(janela)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(t) = trancou {
        return Ok(t);
    }
    let segundos: Option<i64> = sqlx::query_scalar(
        "select greatest(1, ceil(extract(epoch from presa_ate - now())))::bigint from entradas where chave = $1",
    )
    .bind(chave.as_slice())
    .fetch_optional(&mut **tx)
    .await?
    .flatten();
    Err(Erro::MuitasTentativas { segundos: segundos.unwrap_or(1) })
}
