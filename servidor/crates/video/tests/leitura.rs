//! As conversas que já houve são prontuário: quem abre fica no histórico, e a clínica ao lado não abre.
#![allow(clippy::unwrap_used)]

use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::permissao::Cargo::{Profissional, Recepcao};
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn abrir_as_conversas_fica_no_historico(dono: PgPool) {
    let b = Banca::nova(dono, video::rotas()).await;
    let (c, tipo, horario, a) = (&b.casas[0], Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    for (sql, id) in [
        (
            "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, por_video) values ($1, $2, 'Sessão', 45, true)",
            tipo,
        ),
        (
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, criado_por) \
          select $1, $2, $3, $4, t.id, now(), now() + interval '45 minutes', $5 from tipos_atendimento t where t.clinica_id = $1 and t.por_video",
            horario,
        ),
        (
            "insert into atendimentos (clinica_id, id, paciente_id, profissional_id, compromisso_id) \
          select $1, $2, $3, $4, h.id from compromissos h where h.clinica_id = $1 and h.criado_por = $5",
            a,
        ),
    ] {
        let mut q = sqlx::query(sql).bind(c.id).bind(id);
        if id != tipo {
            q = q.bind(c.paciente).bind(c.profissional);
            q = q.bind(c.pessoas[&Profissional].id);
        }
        q.execute(&b.dono).await.unwrap();
    }
    let lidos = async || -> i64 {
        sqlx::query_scalar(
            "select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario' and alvo_id = $1 and usuario_id = $2",
        )
        .bind(c.paciente)
        .bind(c.pessoas[&Profissional].id)
        .fetch_one(&b.dono)
        .await
        .unwrap()
    };
    let rota = format!("/atendimentos/{a}/video");
    assert_eq!(b.pede(1, Profissional, "GET", &rota, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Recepcao, "GET", &rota, None).await.0, S::FORBIDDEN);
    assert_eq!(lidos().await, 0);
    let (st, v) = b.pede(0, Profissional, "GET", &rota, None).await;
    assert_eq!((st, lidos().await), (S::OK, 1), "{v}");
}
