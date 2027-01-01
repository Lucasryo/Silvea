//! Quem está dentro deste painel agora, quem tentou entrar e não conseguiu, e o que falta para a casa ficar fechada.

use axum::{Json, extract::State, http::StatusCode};
use nucleo::{Erro, Resposta, erro::Caminho};
use serde_json::{Value, json};
use sqlx::types::Json as J;
use uuid::Uuid;

use crate::{
    Casa,
    clinicas::historia,
    quem::{Papel, Quem},
};

/// Uma coisa que deveria ser verdade. A tela mostra as que não são primeiro.
fn trava(certo: bool, titulo: &str, bem: impl Into<String>, mal: impl Into<String>) -> Value {
    json!({ "certo": certo, "titulo": titulo, "texto": if certo { bem.into() } else { mal.into() } })
}

pub async fn seguranca(State(casa): State<Casa>, q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let sessoes: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select s.id, u.nome as quem, u.papel, s.criada_em, s.vista_em, s.origem, s.aparelho, s.id = $1 as esta \
           from plataforma_sessoes s join plataforma_usuarios u on u.id = s.usuario_id and u.ativo where s.expira_em > now() order by s.id <> $1, s.vista_em desc) x",
    )
    .bind(q.sessao)
    .fetch_one(&mut *tx)
    .await?;
    // De hora em hora, quantas entradas foram recusadas, na clínica e aqui.
    let entradas: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select 24 - g as i, coalesce(sum(h.pedidos), 0) as pedidos, coalesce(sum(h.recusados), 0) as recusadas \
           from generate_series(0, 23) g left join plataforma_rotas_horas h on h.hora = date_trunc('hour', now()) - make_interval(hours => g) \
             and h.rota in ('POST /entrar', 'POST /entrar/codigo', 'POST /plataforma/entrar', 'POST /plataforma/entrar/codigo') group by g order by 1) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let redes: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select r.origem, count(*) as vezes, max(r.em) as ultima, count(distinct r.clinica_id) as clinicas, \
           min(c.nome) as clinica, bool_or(r.rota like '/plataforma/%') as painel from plataforma_registros r left join clinicas c on c.id = r.clinica_id \
         where r.origem is not null and r.em > now() - interval '7 days' group by r.origem order by 2 desc limit 12) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let clinicas: J<Value> = sqlx::query_scalar(
        "select coalesce(jsonb_agg(to_jsonb(x)), '[]') from (select c.id, c.nome, f.pessoas, f.com_fator, f.sessoes, f.presas from contas_das_clinicas() f \
           join clinicas c on c.id = f.clinica_id join contratos k on k.clinica_id = c.id and k.situacao not in ('encerrada') order by f.presas desc, c.nome) x",
    )
    .fetch_one(&mut *tx)
    .await?;
    let (donos, sem_fator, reservas, vencendo, sem_uso, copia, prova): (i64, i64, i64, i64, i64, Option<bool>, Option<bool>) = sqlx::query_as(
        "select (select count(*) from plataforma_usuarios where ativo and papel = 'dono'), \
           (select count(*) from plataforma_usuarios u where u.ativo and not exists (select 1 from plataforma_fatores f where f.usuario_id = u.id and f.ligado_em is not null)), \
           (select count(*) from plataforma_reservas where usuario_id = $1 and usada_em is null), \
           (select count(*) from plataforma_chaves where cortada_em is null and expira_em between now() and now() + interval '14 days'), \
           (select count(*) from plataforma_chaves where cortada_em is null and expira_em > now() and coalesce(usada_em, criada_em) < now() - interval '30 days'), \
           (select certo and quando > now() - interval '26 hours' from plataforma_marcas where nome = 'copia'), \
           (select certo and quando > now() - interval '8 days' from plataforma_marcas where nome = 'prova')",
    )
    .bind(q.id)
    .fetch_one(&mut *tx)
    .await?;
    let (canal, batida): (bool, Option<bool>) = sqlx::query_as(
        "select exists (select from plataforma_canais where ativo and ultimo_em is not null and ultimo_erro is null), \
           (select certo and quando > now() - interval '1 hour' from plataforma_marcas where nome = 'batida')",
    )
    .fetch_one(&mut *tx)
    .await?;
    let (total, quebrou): (i64, Option<i64>) =
        sqlx::query_as("select total, quebrou from confere_historico()").fetch_one(&mut *tx).await?;
    tx.commit().await?;
    let mut travas = vec![
        trava(
            quebrou.is_none(),
            "Auditoria inteira",
            format!("As {total} linhas conferem, da primeira à última."),
            format!(
                "A linha {} não confere com a anterior. Alguém mexeu no banco por fora.",
                quebrou.unwrap_or(0)
            ),
        ),
        trava(
            copia == Some(true) && prova == Some(true),
            "Cópia que volta",
            "A última saiu da máquina e a prova voltou certa.",
            "Falta uma cópia recente fora da máquina, ou a prova de que ela volta.",
        ),
        trava(
            canal && batida == Some(true),
            "Alguém recebe o aviso",
            "Um canal já recebeu, e a batida de fora está em dia.",
            match (canal, batida) {
                (false, _) => "Nenhum canal provado. Ligue um em Alertas, Para onde avisa, e mande um teste.",
                (true, None) => {
                    "Falta a batida: se a máquina inteira parar, nada daqui avisa. No servidor: ./instala.sh aviso"
                }
                (true, _) => {
                    "A batida não está chegando lá fora. Confira o endereço de AVISO_BATIDA no servidor."
                }
            },
        ),
        trava(
            casa.app.config.cookie_seguro,
            "Só por https",
            "A sessão nunca viaja aberta.",
            "Este servidor aceita entrada sem https. Só serve para desenvolver.",
        ),
        trava(
            donos >= 2,
            "Mais de um dono",
            format!("{donos} pessoas podem mudar a equipe."),
            "Só uma pessoa manda aqui. Se ela perder o celular, a volta é pelo servidor.",
        ),
        trava(
            sem_fator == 0,
            "Código no celular de todos",
            "Ninguém entra só com senha.",
            if sem_fator == 1 {
                "Uma pessoa da equipe ainda não ligou. Só entra depois de ligar.".to_owned()
            } else {
                format!("{sem_fator} pessoas da equipe ainda não ligaram. Só entram depois de ligar.")
            },
        ),
        trava(
            reservas >= 3,
            "Seus códigos de reserva",
            format!("Você ainda tem {reservas}."),
            format!("Você tem {reservas}. Sem o celular e sem eles, só o servidor deixa voltar."),
        ),
        trava(
            vencendo == 0 && sem_uso == 0,
            "Chaves em dia",
            "Nenhuma vencendo nem esquecida.",
            format!("Vencendo em 14 dias: {vencendo}. Sem uso há um mês: {sem_uso}."),
        ),
    ];
    travas.sort_by_key(|t| t["certo"] == true);
    Ok(Json(
        json!({ "sessoes": sessoes, "entradas": entradas, "redes": redes, "clinicas": clinicas, "travas": travas }),
    ))
}

/// Fecha uma sessão na hora. A própria, qualquer um; a de outra pessoa, só quem manda.
pub async fn encerra(State(casa): State<Casa>, q: Quem, Caminho(id): Caminho<Uuid>) -> Resposta<StatusCode> {
    let mut tx = casa.tx().await?;
    let (de, nome): (Uuid, String) = sqlx::query_as(
        "select u.id, u.nome from plataforma_sessoes s join plataforma_usuarios u on u.id = s.usuario_id where s.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    if de != q.id && q.papel != Papel::Dono {
        return Err(Erro::SemAcesso);
    }
    sqlx::query("delete from plataforma_sessoes where id = $1").bind(id).execute(&mut *tx).await?;
    historia(&mut tx, &q, "encerrou_sessao", None, json!({ "nome": nome })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Fica só esta.
pub async fn encerra_outras(State(casa): State<Casa>, q: Quem) -> Resposta<Json<Value>> {
    let mut tx = casa.tx().await?;
    let n = sqlx::query("delete from plataforma_sessoes where usuario_id = $1 and id <> $2")
        .bind(q.id)
        .bind(q.sessao)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n > 0 {
        historia(&mut tx, &q, "encerrou_outras", None, json!({ "quantas": n })).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({ "encerradas": n })))
}
