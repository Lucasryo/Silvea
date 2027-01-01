//! O e-mail de quem comprou. Enquanto ele não foi provado, a própria pessoa corrige: um erro de digitação não pode deixar
//! a clínica sem recibo e sem senha de volta. Depois de provado, quem troca por fora é a Silvea, com o segundo fator e o
//! motivo: os dois endereços ficam sabendo e a pessoa entra de novo.

use axum::{Extension, Json, extract::State};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    erro::{Caminho, Corpo},
    eventos::publica,
    senha::SENHA_MAX,
    sessao::{Quem as DaClinica, resume},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::rotas::{freia_em, monta};
use crate::{
    Casa,
    clinicas::{historia, medido, parece_email, uma_inteira},
    fator,
    quem::Atende,
};

const POR_MINUTO: u16 = 5;

fn limpo(e: &str) -> Resposta<String> {
    let e = e.trim().to_lowercase();
    if parece_email(&e) {
        Ok(e)
    } else {
        Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."))
    }
}

/// Dois na mesma clínica com o mesmo e-mail não entram.
fn traduz(e: sqlx::Error) -> Erro {
    let e = Erro::from(e);
    if e.regra() == Some("usuarios_clinica_id_email_key") {
        Erro::conflito("email_repetido", "Outra pessoa da clínica já usa este e-mail.")
    } else {
        e
    }
}

/// A conta de senha errada é a mesma da entrada: sessão roubada não descobre a senha por aqui.
async fn exige_senha(app: &App, s: &Sessao, senha: String) -> Resposta<()> {
    let errada = || Erro::invalido("senha_errada", "A senha não confere.");
    if senha.len() > SENHA_MAX {
        return Err(errada());
    }
    let chave = resume(&s.email);
    let mut tx = app.tx(s).await?;
    let pode: Option<String> = sqlx::query_scalar(
        "with t as (insert into entradas as e (clinica_id, chave) values ($1, $2) \
           on conflict (clinica_id, chave) do update set em = now(), \
             erros = case when e.presa_ate is not null or e.em < now() - interval '15 minutes' then 1 else e.erros + 1 end, \
             presa_ate = case when e.presa_ate is null and e.em >= now() - interval '15 minutes' and e.erros + 1 >= 5 \
               then now() + interval '1 minute' end \
           where e.presa_ate is null or e.presa_ate <= now() returning 1) \
         select senha_hash from usuarios where id = $3 and ativo and exists (select from t)",
    )
    .bind(s.clinica.id)
    .bind(chave.as_slice())
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let guardada = pode.ok_or(Erro::MuitasTentativas { segundos: 60 })?;
    if !app.confere_dentro(senha, guardada).await? {
        return Err(errada());
    }
    let mut tx = app.tx(s).await?;
    sqlx::query("delete from entradas where chave = $1").bind(chave.as_slice()).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Corrige {
    email: String,
    senha: String,
}

/// `PUT /assinatura/email`: a própria pessoa, na tela de pagamento, enquanto não provou o e-mail de hoje.
pub async fn corrige(
    State(app): State<App>,
    Extension(casa): Extension<Casa>,
    DaClinica(s): DaClinica,
    Corpo(m): Corpo<Corrige>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::ConfigurarModulos)?;
    let email = limpo(&m.email)?;
    freia_em(&app, &s, "email", POR_MINUTO)?;
    exige_senha(&app, &s, m.senha).await?;
    let mut tx = casa.tx().await?;
    let era: Option<String> = sqlx::query_scalar("select corrige_email($1, $2, $3, false)")
        .bind(s.clinica.id)
        .bind(s.usuario)
        .bind(&email)
        .fetch_one(&mut *tx)
        .await
        .map_err(traduz)?;
    if era.is_none() {
        return Err(Erro::conflito(
            "email_ja_confirmado",
            "Este e-mail já foi confirmado, ou é o mesmo. Para trocar, fale com a Silvea.",
        ));
    }
    publica(&mut tx, s.clinica.id, "sessao", s.usuario, 0).await?;
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, s.usuario).await;
    Ok(Json(monta(&casa, &s).await?))
}

#[derive(Deserialize)]
pub struct Troca {
    email: String,
    motivo: String,
    codigo: String,
}

/// `PUT /plataforma/clinicas/{id}/email`.
pub async fn troca(
    State(casa): State<Casa>,
    Atende(q): Atende,
    Caminho(id): Caminho<Uuid>,
    Corpo(m): Corpo<Troca>,
) -> Resposta<Json<Value>> {
    let email = limpo(&m.email)?;
    let motivo = medido(&m.motivo, 3, 300, "Motivo")?;
    let mut tx = casa.tx().await?;
    if let Err(e) = fator::confere(&casa, &mut tx, q.id, &m.codigo).await? {
        tx.commit().await?;
        return Err(e);
    }
    // O código já foi gasto: o que vier depois não devolve a vez dele.
    tx.commit().await?;
    let mut tx = casa.tx().await?;
    let quem: Option<(Uuid, String)> = sqlx::query_as("select usuario_id, nome from quem_comprou($1)")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
    let (usuario, nome) = quem.ok_or_else(|| {
        Erro::conflito(
            "sem_quem_comprou",
            "Não dá para saber de quem é o e-mail da compra: a clínica tem mais de uma pessoa na gerência. Peça a uma delas para trocar em Equipe.",
        )
    })?;
    let era: Option<String> = sqlx::query_scalar("select corrige_email($1, $2, $3, true)")
        .bind(id)
        .bind(usuario)
        .bind(&email)
        .fetch_one(&mut *tx)
        .await
        .map_err(traduz)?;
    let era = era.ok_or_else(|| Erro::invalido("email_igual", "Este já é o e-mail da compra."))?;
    historia(
        &mut tx,
        &q,
        "trocou_email_da_compra",
        id,
        json!({ "pessoa": nome, "de": era, "para": email, "motivo": motivo }),
    )
    .await?;
    publica(&mut tx, id, "sessao", usuario, 0).await?;
    let v = uma_inteira(&casa, &mut tx, id).await?;
    tx.commit().await?;
    casa.app.esquece_pessoa(id, usuario).await;
    Ok(Json(v))
}
