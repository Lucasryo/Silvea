//! Usar o que o plano inclui. Fora da regra (espera, limite, atraso) só passa com motivo, e só quem cuida do dinheiro
//! libera. Todo uso se desfaz.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Erro, Permissao, Resposta,
    banco::Tx,
    erro::{Caminho, Corpo},
    novo_id,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    adesoes::{le, saldos},
    planos::entra,
    tipos::{Dia, Versao, hoje, registra, texto, traduz},
};

#[derive(Deserialize)]
pub struct Usar {
    id: Option<Uuid>,
    paciente_id: Uuid,
    procedimento_id: Uuid,
    compromisso_id: Option<Uuid>,
    /// Motivo de quem libera fora da regra.
    liberado: Option<String>,
}

fn data(d: Dia) -> String {
    format!("{:02}/{:02}/{}", d.0.day(), u8::from(d.0.month()), d.0.year())
}

/// A visita que terminou antes de alguém marcar o plano já nasceu cobrada. Com o uso, a cobrança que ninguém pagou sai;
/// desfeito o uso, ela volta. Qual visita é do plano segue a mesma conta de `produz_da_visita`: a do uso ou a do dia.
async fn acerta_a_visita(tx: &mut Tx, uso: Uuid) -> Resposta<()> {
    sqlx::query(
        "with v as materialized (select c.clinica_id, c.id, u.desfeito_em is null as vale from clube_usos u \
              join clinicas k on k.id = u.clinica_id \
              join compromissos c on c.clinica_id = u.clinica_id and c.paciente_id = u.paciente_id and c.situacao = 'finalizado' \
              where u.id = $1 and (c.id = u.compromisso_id or c.inicio >= u.dia::timestamp at time zone k.fuso \
                                   and c.inicio < (u.dia + 1)::timestamp at time zone k.fuso)) \
         select case when v.vale then recolhe_da_visita(v.clinica_id, v.id, 'A visita foi pelo plano da clínica.')::text \
                     else produz_da_visita(v.clinica_id, v.id)::text end \
         from v where not v.vale or exists (select 1 from producao p where p.clinica_id = v.clinica_id and p.compromisso_id = v.id \
               and p.situacao = 'aguarda' and p.convenio_id is null and p.pacote_uso_id is null)",
    )
    .bind(uso)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn usa(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(adesao): Caminho<Uuid>,
    Corpo(u): Corpo<Usar>,
) -> Resposta<(StatusCode, Json<Value>)> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let liberado = texto(u.liberado, 200, "Motivo")?;
    if liberado.is_some() {
        s.exige(Permissao::EditarFinanceiro)?;
    }
    let id = u.id.unwrap_or_else(novo_id);
    let mut tx = app.tx(&s).await?;
    // Dois balcões gastando a última vez: um espera o outro.
    sqlx::query("select 1 from clube_adesoes where id = $1 for update")
        .bind(adesao)
        .execute(&mut *tx)
        .await?;
    let a = le(&mut tx, &s, adesao).await?;
    let ja: bool =
        sqlx::query_scalar("select exists (select 1 from clube_usos where id = $1 and adesao_id = $2)")
            .bind(id)
            .bind(adesao)
            .fetch_one(&mut *tx)
            .await?;
    if !ja {
        if a.situacao != "ativa" {
            return Err(Erro::conflito("plano_cancelado", "Este plano está cancelado."));
        }
        let dia = hoje(&mut tx, &s).await?;
        let saldo = saldos(&mut tx, adesao, dia).await?;
        let item = saldo
            .iter()
            .find(|x| x.procedimento_id == u.procedimento_id)
            .ok_or_else(|| Erro::conflito("nao_inclui", "O plano não inclui este procedimento."))?;
        if liberado.is_none() {
            let libera = Dia(a.inicio.0 + time::Duration::days(i64::from(a.contrato.carencia_dias)));
            if dia < libera.0 {
                return Err(Erro::conflito(
                    "na_espera",
                    format!("O plano começa a valer em {}.", data(libera)),
                ));
            }
            if a.atrasadas > 0 {
                return Err(Erro::conflito(
                    "em_atraso",
                    "Há mensalidade vencida. Receba ou peça para alguém liberar.",
                ));
            }
            if item.vezes.is_some_and(|v| item.usadas >= i64::from(v)) {
                return Err(Erro::conflito(
                    "limite_usado",
                    format!("O plano já foi todo usado. Volta em {}.", data(item.volta_em)),
                ));
            }
        }
        let novo = sqlx::query(
            "insert into clube_usos (clinica_id, id, adesao_id, paciente_id, procedimento_id, compromisso_id, dia, valor, liberado, por) \
             select $1, $2, $3, x.paciente_id, p.id, $6, $7, p.preco, $8, $9 from procedimentos p join clube_pessoas x \
               on x.adesao_id = $3 and x.paciente_id = $4 and x.saiu_em is null where p.id = $5",
        )
        .bind(s.clinica.id)
        .bind(id)
        .bind(adesao)
        .bind(u.paciente_id)
        .bind(u.procedimento_id)
        .bind(u.compromisso_id)
        .bind(dia)
        .bind(&liberado)
        .bind(s.usuario)
        .execute(&mut *tx)
        .await
        .map_err(traduz)?
        .rows_affected();
        if novo == 0 {
            return Err(Erro::conflito("fora_do_plano", "Esta pessoa não está neste plano."));
        }
        acerta_a_visita(&mut tx, id).await?;
        let conta = json!({ "uso_id": id, "procedimento_id": u.procedimento_id, "paciente_id": u.paciente_id, "liberado": liberado });
        registra(&mut tx, &s, "usou_plano", ("clube", adesao, a.versao), conta).await?;
    }
    let dia = hoje(&mut tx, &s).await?;
    let saldo = saldos(&mut tx, adesao, dia).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({ "id": id, "saldo": saldo }))))
}

pub async fn desfaz(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(v): Corpo<Versao>,
) -> Resposta<Json<Value>> {
    entra(&app, &s, Permissao::VenderPacote).await?;
    let mut tx = app.tx(&s).await?;
    let adesao: Option<Uuid> = sqlx::query_scalar(
        "update clube_usos set desfeito_em = now(), desfeito_por = $3, versao = versao + 1 \
         where id = $1 and versao = $2 and desfeito_em is null returning adesao_id",
    )
    .bind(id)
    .bind(v.versao)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(adesao) = adesao else {
        let existe: bool = sqlx::query_scalar("select exists (select 1 from clube_usos where id = $1)")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        return Err(if existe { Erro::VersaoAntiga } else { Erro::NaoEncontrado });
    };
    acerta_a_visita(&mut tx, id).await?;
    let a = le(&mut tx, &s, adesao).await?;
    registra(&mut tx, &s, "desfez_uso", ("clube", adesao, a.versao), json!({ "uso_id": id })).await?;
    let dia = hoje(&mut tx, &s).await?;
    let saldo = saldos(&mut tx, adesao, dia).await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "saldo": saldo })))
}
