#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

const ROTA: &str = "/relatorios/margem?de=2026-11-01&ate=2026-11-30";

/// Duas visitas de Consulta, com desconto do orçamento, material, taxa e repasse fechado, e uma de Exame em mês aberto.
/// Uma visita teve só a consulta; a outra juntou os dois, e o tempo dela não é de nenhum.
async fn mes(b: &Banca, n: usize) {
    let c = &b.casas[n];
    let quem = c.pessoas[&Cargo::Financeiro].id;
    let mut tx = b.dono.begin().await.unwrap();
    sqlx::query("set local session_replication_role = replica").execute(&mut *tx).await.unwrap();
    let (consulta, exame, regra, fecha, so, dupla) =
        (novo_id(), novo_id(), novo_id(), novo_id(), novo_id(), novo_id());
    for (id, nome) in [(consulta, "Consulta"), (exame, "Exame")] {
        sqlx::query("insert into procedimentos (clinica_id, id, nome, preco) values ($1, $2, $3, 0)")
            .bind(c.id)
            .bind(id)
            .bind(nome)
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    for (id, dia) in [(so, "2026-11-10"), (dupla, "2026-11-11")] {
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, criado_por, \
               chegou_em, comecou_em, terminou_em) \
             select $1, $2, $3, $4, $2, h, h + interval '30 minutes', \
               'finalizado', $5, h, h, h + interval '40 minutes' from (select ($6 || ' 09:00-03')::timestamptz as h) x",
        )
        .bind(c.id).bind(id).bind(c.paciente).bind(c.profissional).bind(quem).bind(dia)
        .execute(&mut *tx).await.unwrap();
    }
    sqlx::query("insert into repasse_fechamentos (clinica_id, id, profissional_id, mes, total, resumo, resumo_hash, fechado_por) values ($1, $2, $3, '2026-11-01', 0, '{}', '\\x01', $4)")
        .bind(c.id).bind(fecha).bind(c.profissional).bind(quem).execute(&mut *tx).await.unwrap();
    // valor, desconto (material e abatido juntos), abatido, taxa, repasse
    for (proc, visita, valor, desconto, abatido, taxa, repasse) in [
        (consulta, so, 30_000_i64, 7_000_i64, 2_000_i64, 600_i64, Some(10_000_i64)),
        (consulta, dupla, 20_000, 0, 0, 0, Some(9_000)),
        (exame, dupla, 9_000, 0, 0, 0, None),
    ] {
        let id = novo_id();
        sqlx::query(
            "insert into producao (clinica_id, id, profissional_id, paciente_id, procedimento_id, compromisso_id, lancamento_id, dia, mes, \
               mes_feito, valor, desconto, abatido, taxa, situacao, recebido_em, fechamento_id) \
             values ($1, $2, $3, $4, $5, $6, $2, '2026-11-10', '2026-11-01', '2026-11-01', $7, $8, $9, $10, 'recebido', '2026-11-12', $11)",
        )
        .bind(c.id).bind(id).bind(c.profissional).bind(c.paciente).bind(proc).bind(visita).bind(valor)
        .bind(desconto).bind(abatido).bind(taxa).bind(repasse.map(|_| fecha))
        .execute(&mut *tx).await.unwrap();
        if let Some(r) = repasse {
            sqlx::query("insert into repasse_linhas (clinica_id, fechamento_id, dia, producao_id, situacao, valor, desconto, taxa, regra_id, repasse, retido) values ($1, $2, '2026-11-10', $3, 'recebido', $4, $5, $6, $7, $8, 0)")
                .bind(c.id).bind(fecha).bind(id).bind(valor).bind(desconto).bind(taxa).bind(regra).bind(r)
                .execute(&mut *tx).await.unwrap();
        }
    }
    tx.commit().await.unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_margem_fecha_a_conta_e_diz_o_que_nao_sabe(dono: PgPool) {
    let b = Banca::nova(dono, relatorios::rotas()).await;
    mes(&b, 0).await;
    let (st, r) = b.pede(0, Cargo::Financeiro, "GET", ROTA, None).await;
    assert_eq!(st, S::OK, "{r}");
    // Entrou 28.000 + 20.000; saíram 5.000 de material, 600 de taxa e 19.000 de repasse. Sobram 23.400, 11.700 por visita.
    // Só a visita de 40 minutos conta no tempo: 11.700 em 40 minutos são 17.550 por hora.
    let sem = "sem dado";
    assert_eq!(
        r["linhas"],
        json!([
            ["Consulta", 2, 24_000, 2_500, 300, 9_500, 11_700, 4_875, 40, 17_550],
            ["Exame", 1, 9_000, sem, 0, sem, sem, sem, sem, sem],
        ])
    );
    let (st, t) = b.papel(0, Cargo::Gerencia, "/relatorios/margem/papel?de=2026-11-01&ate=2026-11-30").await;
    assert!(st == S::OK && t.contains("sem dado") && t.contains("R$ 117,00"), "{t}");
    let c = b.pede_arquivo(0, Cargo::Gerencia, "GET", &format!("{ROTA}&formato=csv"), vec![]).await.2;
    assert!(String::from_utf8(c).unwrap().contains("Exame;1;90,00;sem dado;0,00;sem dado;"));
}

/// O que entrou depois do repasse rende a parte de quem atende como ajuste, e ela também sai da sobra.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_margem_conta_o_ajuste_do_repasse(dono: PgPool) {
    let b = Banca::nova(dono, relatorios::rotas()).await;
    mes(&b, 0).await;
    sqlx::query(
        "insert into repasse_ajustes (clinica_id, id, profissional_id, mes, valor, motivo, producao_id, criado_por) \
         select d.clinica_id, gen_random_uuid(), d.profissional_id, '2026-12-01', 2000, 'Recusa recuperada', d.id, $2 from producao d where d.clinica_id = $1 and d.valor = 30000",
    )
    .bind(b.casas[0].id)
    .bind(b.casas[0].pessoas[&Cargo::Financeiro].id)
    .execute(&b.dono)
    .await
    .unwrap();
    let r = b.pede(0, Cargo::Financeiro, "GET", ROTA, None).await.1;
    // Os 9.500 por visita viram 10.500, e a sobra perde os mesmos 1.000.
    assert_eq!((&r["linhas"][0][5], &r["linhas"][0][6]), (&json!(10_500), &json!(10_700)), "{r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn margem_e_modulo_e_nao_olha_o_vizinho(dono: PgPool) {
    let b = Banca::nova(dono, relatorios::rotas()).await;
    mes(&b, 1).await;
    let r = b.pede(0, Cargo::Gerencia, "GET", ROTA, None).await.1;
    assert_eq!(r["linhas"], json!([]), "a margem da outra casa não aparece");
    let doutor = b.casas[1].profissional;
    let (st, _) = b.pede(0, Cargo::Gerencia, "GET", &format!("{ROTA}&profissional_id={doutor}"), None).await;
    assert_eq!(st, S::NOT_FOUND);
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", ROTA, None).await.0, S::FORBIDDEN);

    let tem = async || {
        let v: Value = b.pede(0, Cargo::Gerencia, "GET", "/relatorios", None).await.1;
        v["itens"].as_array().unwrap().iter().any(|i| i["id"] == "margem")
    };
    assert!(tem().await);
    sqlx::query(
        "insert into modulos_clinica (clinica_id, modulo, estado) values ($1, 'margem', 'desligado')",
    )
    .bind(b.casas[0].id)
    .execute(&b.dono)
    .await
    .unwrap();
    b.app.esquece(b.casas[0].id).await;
    assert!(!tem().await);
    for rota in [ROTA, "/relatorios/margem/papel?de=2026-11-01&ate=2026-11-30"] {
        let (st, r) = b.pede(0, Cargo::Gerencia, "GET", rota, None).await;
        assert_eq!((st, &r["erro"]["codigo"]), (S::FORBIDDEN, &json!("modulo_desligado")), "{rota}");
    }
}
