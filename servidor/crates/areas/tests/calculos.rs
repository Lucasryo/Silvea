#![allow(clippy::unwrap_used, clippy::panic)]
//! As contas da consulta por inteiro: o que vem da ficha e do exame, quem vê o quê, e que nada é gravado.

mod comum;

use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn nair(b: &apoio::Banca) -> Uuid {
    let c = &b.casas[0];
    sqlx::query("update pacientes set nascimento = '1968-03-14' where id = $1")
        .bind(c.paciente)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query(
        "insert into pacientes_ficha (clinica_id, paciente_id, sexo) values ($1, $2, 'feminino') \
         on conflict (clinica_id, paciente_id) do update set sexo = 'feminino'",
    )
    .bind(c.id)
    .bind(c.paciente)
    .execute(&b.dono)
    .await
    .unwrap();
    c.paciente
}

async fn exame(b: &apoio::Banca, dias: i32, nome: &str, valor: f64, unidade: Option<&str>) -> Uuid {
    let (c, id) = (&b.casas[0], novo_id());
    sqlx::query(
        "with e as (insert into exames (clinica_id, id, paciente_id, nome, feito_em, registrado_por) \
             values ($1, $2, $3, 'Função renal', current_date - $4, $5) returning id) \
         insert into exame_itens (clinica_id, exame_id, ordem, nome, valor, unidade) select $1, id, 0, $6, $7, $8 from e",
    )
    .bind(c.id)
    .bind(id)
    .bind(c.paciente)
    .bind(dias)
    .bind(c.pessoas[&Profissional].id)
    .bind(nome)
    .bind(valor)
    .bind(unidade)
    .execute(&b.dono)
    .await
    .unwrap();
    id
}

fn da<'a>(v: &'a Value, id: &str) -> &'a Value {
    v["contas"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap_or_else(|| panic!("sem {id}: {v}"))
}
fn ids(v: &Value) -> Vec<&str> {
    v["contas"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_conta_sai_com_o_que_esta_na_ficha(dono: PgPool) {
    let b = banca(dono).await;
    let p = nair(&b).await;
    let rota = format!("/pacientes/{p}/calculos");
    let v = certo(&b, "GET", &rota, Value::Null).await;
    assert!(da(&v, "imc")["resultado"].is_null());
    assert_eq!(da(&v, "imc")["falta"][0]["id"], "peso");

    let medidas = json!({ "ficha": "antropometria", "valores": { "peso": 78, "altura": 162 } });
    certo(&b, "POST", &format!("/pacientes/{p}/avaliacoes"), medidas).await;
    exame(&b, 700, "Creatinina", 70.7, Some("µmol/L")).await;
    exame(&b, 20, "Creatinina", 1.2, Some("mg/dL")).await;
    exame(&b, 5, "Creatinina urinária", 90.0, Some("mg/dL")).await;
    let v = certo(&b, "GET", &rota, Value::Null).await;
    let f = da(&v, "filtracao");
    assert_eq!(f["resultado"]["texto"], "52", "{f}");
    assert_eq!(f["usou"][0]["de"], "exame");
    assert_eq!(f["no_tempo"].as_array().unwrap().len(), 2);
    // A tela lê a data como texto, e a do exame é a mesma da linha do tempo.
    let em = f["usou"][0]["em"].as_str().expect("data em texto");
    assert_eq!((em.len(), &em[4..5], &em[7..8]), (10, "-", "-"));
    assert_eq!(f["no_tempo"][1]["em"], em);
    assert_eq!(da(&v, "imc")["resultado"]["texto"], "29,7");

    // Trocar um número refaz, e não grava nada.
    let antes = conta(&b, "select count(*) from avaliacoes").await;
    let v = certo(&b, "POST", &rota, json!({ "valores": { "peso": 60, "creatinina": 90 } })).await;
    assert_eq!(da(&v, "imc")["resultado"]["texto"], "22,9");
    assert_eq!(da(&v, "imc")["usou"][0]["de"], "agora");
    assert!(da(&v, "filtracao")["resultado"].is_null());
    assert_eq!(v["fora"]["creatinina"], "Vai de 0,1 a 30 mg/dL.");
    assert_eq!(conta(&b, "select count(*) from avaliacoes").await, antes);
    assert_eq!(conta(&b, "select count(*) from auditoria where acao like '%calcul%'").await, 0);

    // O exame mais novo, sem unidade, não deixa o antigo passar por atual. Retirado, o antigo volta.
    let id = exame(&b, 1, "Creatinina", 1.5, None).await;
    let v = certo(&b, "GET", &rota, Value::Null).await;
    assert!(da(&v, "filtracao")["falta"][0]["porque"].as_str().unwrap().contains("não diz a unidade"));
    sqlx::query("update exames set retirado_em = now(), retirado_por = registrado_por, retirado_motivo = 'veio sem unidade', versao = versao + 1 where id = $1")
        .bind(id)
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(da(&certo(&b, "GET", &rota, Value::Null).await, "filtracao")["resultado"]["texto"], "52");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn medida_escrita_na_pessoa_errada_nao_conta(dono: PgPool) {
    let b = banca(dono).await;
    let p = nair(&b).await;
    let a = atendimento(&b, p).await;
    let medidas =
        json!({ "ficha": "antropometria", "valores": { "peso": 78, "altura": 162 }, "atendimento_id": a });
    certo(&b, "POST", &format!("/pacientes/{p}/avaliacoes"), medidas).await;
    let rota = format!("/pacientes/{p}/calculos");
    assert!(!da(&certo(&b, "GET", &rota, Value::Null).await, "imc")["resultado"].is_null());
    encerra(&b, a).await;
    sqlx::query("update atendimentos set enganado_em = now(), enganado_por = encerrado_por, enganado_motivo = 'era de outra pessoa' where id = $1")
        .bind(a)
        .execute(&b.dono)
        .await
        .unwrap();
    assert!(da(&certo(&b, "GET", &rota, Value::Null).await, "imc")["resultado"].is_null());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_gestacao_anda_ate_dizer_que_terminou(dono: PgPool) {
    let b = banca(dono).await;
    let p = nair(&b).await;
    sqlx::query("update pacientes set nascimento = '1996-03-14' where id = $1")
        .bind(p)
        .execute(&b.dono)
        .await
        .unwrap();
    let (rota, grava) = (format!("/pacientes/{p}/calculos"), format!("/pacientes/{p}/avaliacoes"));
    let dum = dia(&b, -133).await;
    certo(&b, "POST", &grava, json!({ "ficha": "gestacao", "valores": { "dum": dum } })).await;
    let v = certo(&b, "GET", &rota, Value::Null).await;
    assert_eq!(da(&v, "gestacao")["resultado"]["texto"], "19 semanas");
    assert!(da(&v, "filtracao")["nao_vale"].as_str().unwrap().contains("gestação"));
    let us = json!({ "ficha": "gestacao", "valores": { "us_dia": dia(&b, -77).await, "us_semanas": 9, "us_dias": 2 } });
    certo(&b, "POST", &grava, us).await;
    let v = certo(&b, "GET", &rota, Value::Null).await;
    assert_eq!(da(&v, "gestacao")["avisos"].as_array().unwrap().len(), 1);
    certo(&b, "POST", &grava, json!({ "ficha": "gestacao", "valores": { "terminou": dia(&b, 0).await } }))
        .await;
    let v = certo(&b, "GET", &rota, Value::Null).await;
    assert!(da(&v, "gestacao")["resultado"].is_null());
    assert!(da(&v, "filtracao")["nao_vale"].is_null());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uma_profissao_nao_ve_a_conta_da_outra(dono: PgPool) {
    let b = banca(dono).await;
    let p = nair(&b).await;
    let rota = format!("/pacientes/{p}/calculos");
    for (area, certas) in [
        ("medica", vec!["filtracao", "imc", "depuracao", "superficie"]),
        ("nutricao", vec!["imc"]),
        ("fisioterapia", vec!["frequencia", "caminhada"]),
        ("psicologia", vec![]),
    ] {
        sqlx::query("update profissionais set area = $2 where id = $1")
            .bind(b.casas[0].profissional)
            .bind(area)
            .execute(&b.dono)
            .await
            .unwrap();
        b.app.esquece(b.casas[0].id).await;
        let (st, v) = b.pede(0, Profissional, "GET", &rota, None).await;
        // Profissão sem conta nenhuma não tem o módulo, mesmo com a outra usando na mesma clínica.
        if certas.is_empty() {
            assert_eq!(codigo(&(st, v)), (403, "modulo_desligado"), "{area}");
            continue;
        }
        assert_eq!((st, ids(&v)), (S::OK, certas), "{area}");
        // Pedir com o número da outra não traz a conta dela.
        let corpo = json!({ "valores": { "creatinina": 1.2, "dum": "2026-08-10" } });
        let (_, v) = b.pede(0, Profissional, "POST", &rota, Some(corpo)).await;
        assert_eq!(ids(&v).contains(&"filtracao"), area == "medica", "{area}");
    }
    // A clínica que é só de outra profissão não tem o módulo, mesmo ligado.
    areas_da(&b, b.casas[0].id, &["psicologia"]).await;
    b.app.esquece_modulos(b.casas[0].id).await;
    recusa(&b, "GET", &rota, Value::Null, (403, "modulo_desligado")).await;
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_permissao_sem_modulo_e_vizinho(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/calculos");
    for (metodo, corpo) in [("GET", None), ("POST", Some(json!({ "valores": {} })))] {
        assert_eq!(b.pede(0, Recepcao, metodo, &rota, corpo.clone()).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(1, Profissional, metodo, &rota, corpo.clone()).await.0, S::NOT_FOUND);
        assert_eq!(b.pede(0, Profissional, metodo, &rota, corpo).await.0, S::OK);
    }
    modulo(&b, b.casas[0].id, "calculos", "desligado").await;
    recusa(&b, "GET", &rota, Value::Null, (403, "modulo_desligado")).await;
}
