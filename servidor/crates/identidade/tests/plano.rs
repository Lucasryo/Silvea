//! O plano da clínica: quanto usou, o que barra e o que nunca barra.
#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{Cargo, limites_plano as lp, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn conta<'a>(v: &'a Value, id: &str) -> &'a Value {
    v["limites"].as_array().unwrap().iter().find(|l| l["id"] == id).unwrap()
}
/// O contrato e os tetos, como o painel grava: pelo papel dele.
async fn painel(dono: &PgPool, sql: &'static str, clinica: Uuid) {
    let mut tx = dono.begin().await.unwrap();
    sqlx::query("set local role silvea_plataforma").execute(&mut *tx).await.unwrap();
    sqlx::query(sql).bind(clinica).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
}
fn pessoa(n: u8) -> Value {
    json!({ "id": novo_id(), "nome": format!("Pessoa {n}"), "email": format!("p{n}@x.exemplo"), "cargo": "Recepcao",
            "senha": "uma frase comprida e boa" })
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn os_nomes_daqui_sao_os_do_banco(dono: PgPool) {
    let l: Vec<String> =
        sqlx::query_scalar("select unnest(limites_que_existem())").fetch_all(&dono).await.unwrap();
    assert_eq!(l, lp::LIMITES.iter().map(|l| l.id).collect::<Vec<_>>());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_contrato_nao_ha_limite_e_com_ele_o_ultimo_lugar_e_de_um_so(dono: PgPool) {
    let b = Banca::com_motor(dono.clone(), identidade::rotas(), identidade::area()).await;
    let (st, v) = b.pede(0, Cargo::Gerencia, "GET", "/plano", None).await;
    assert_eq!((st, &v["plano"], &conta(&v, "pessoas")["teto"]), (S::OK, &Value::Null, &Value::Null));
    let tem = i32::try_from(conta(&v, "pessoas")["usado"].as_i64().unwrap()).unwrap();
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/plano", None).await.0, S::FORBIDDEN);

    painel(
        &dono,
        "insert into contratos (clinica_id, plano_id, responsavel) values ($1, 'essencial', 'Sofia Lins')",
        b.casas[0].id,
    )
    .await;
    sqlx::query("update planos set limites = jsonb_build_object('pessoas', $1) where id = 'essencial'")
        .bind(tem + 1)
        .execute(&dono)
        .await
        .unwrap();
    let antiga: Option<i32> = sqlx::query_scalar("select usuarios_ate from planos where id = 'essencial'")
        .fetch_one(&dono)
        .await
        .unwrap();
    assert_eq!(antiga, Some(tem + 1), "a coluna que as telas já leem anda junto");

    // Um lugar e dois ao mesmo tempo: entra um.
    let (a, z) = tokio::join!(
        b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(pessoa(1))),
        b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(pessoa(2)))
    );
    let mut sts = [a.0, z.0];
    sts.sort();
    assert_eq!(sts, [S::CREATED, S::CONFLICT], "{a:?} {z:?}");
    let (foi, barrada) = if a.0 == S::CREATED { (a.1, z.1) } else { (z.1, a.1) };
    assert_eq!(barrada["erro"]["codigo"], "limite_do_plano");
    let texto = barrada["erro"]["mensagem"].as_str().unwrap();
    assert!(texto.contains(&format!("até {} pessoas", tem + 1)), "{texto}");
    // Repetir o pedido que entrou não é mais um.
    let de_novo = json!({ "id": foi["id"], "nome": foi["nome"], "email": foi["email"], "cargo": "Recepcao", "senha": "uma frase comprida e boa" });
    assert_eq!(b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(de_novo)).await.0, S::CREATED);
    // A vizinha não tem nada com isso.
    assert_eq!(b.pede(1, Cargo::Gerencia, "POST", "/equipe", Some(pessoa(3))).await.0, S::CREATED);

    // Sair abre lugar, e voltar com a casa cheia não entra.
    let caminho = format!("/equipe/{}", foi["id"].as_str().unwrap());
    let muda = |ativo: bool, v: i64| Some(json!({ "ativo": ativo, "versao": v }));
    let (st, p) =
        b.pede(0, Cargo::Gerencia, "PATCH", &caminho, muda(false, foi["versao"].as_i64().unwrap())).await;
    assert_eq!(st, S::OK, "{p}");
    assert_eq!(b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(pessoa(4))).await.0, S::CREATED);
    let (st, e) =
        b.pede(0, Cargo::Gerencia, "PATCH", &caminho, muda(true, p["versao"].as_i64().unwrap())).await;
    assert_eq!((st, e["erro"]["codigo"].as_str()), (S::CONFLICT, Some("limite_do_plano")));

    // Passou do teto porque o teto desceu: ninguém perde o acesso, e quem está dentro continua mudando o próprio.
    sqlx::query("update planos set limites = '{\"pessoas\": 1}' where id = 'essencial'")
        .execute(&dono)
        .await
        .unwrap();
    let (st, _) = b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await;
    assert_eq!(st, S::OK);
    let v = b.pede(0, Cargo::Gerencia, "GET", "/plano", None).await.1;
    assert_eq!(
        (v["plano"]["id"].as_str(), conta(&v, "pessoas")["teto"].as_i64()),
        (Some("essencial"), Some(1))
    );
    assert_eq!(conta(&v, "pessoas")["passou"], "barra");
    assert_eq!(conta(&v, "arquivos_mb")["passou"], "avisa");
    assert!(conta(&v, "ia_mes")["renova_em"].is_string() && conta(&v, "pessoas")["renova_em"].is_null());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_excecao_vence_o_plano_e_acaba_no_dia(dono: PgPool) {
    let b = Banca::com_motor(dono.clone(), identidade::rotas(), identidade::area()).await;
    let c = b.casas[0].id;
    sqlx::query("update planos set limites = '{\"pessoas\": 1, \"ia_mes\": 0}' where id = 'essencial'")
        .execute(&dono)
        .await
        .unwrap();
    painel(
        &dono,
        "insert into contratos (clinica_id, plano_id, responsavel) values ($1, 'essencial', 'Sofia Lins')",
        c,
    )
    .await;
    let teto = async || {
        let v = b.pede(0, Cargo::Gerencia, "GET", "/plano", None).await.1;
        (conta(&v, "pessoas")["teto"].clone(), conta(&v, "ia_mes")["teto"].clone())
    };
    assert_eq!(teto().await, (json!(1), json!(0)));
    painel(
        &dono,
        "insert into limites_clinica (clinica_id, limites) values ($1, \
           '{\"pessoas\": {\"teto\": null, \"ate\": null, \"motivo\": \"Mutirão\"}, \"ia_mes\": {\"teto\": 9, \"ate\": \"2099-01-01\", \"motivo\": \"Teste\"}}')",
        c,
    )
    .await;
    assert_eq!(teto().await, (Value::Null, json!(9)));
    assert_eq!(b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(pessoa(1))).await.0, S::CREATED);
    painel(
        &dono,
        "update limites_clinica set limites = '{\"pessoas\": {\"teto\": 99, \"ate\": \"2020-01-01\", \"motivo\": \"Acabou\"}}', versao = versao + 1 where clinica_id = $1",
        c,
    )
    .await;
    assert_eq!(teto().await, (json!(1), json!(0)));

    // O que não faz sentido o banco não guarda.
    for ruim in [
        "{\"camas\": 3}",
        "{\"pessoas\": 3}",
        "{\"pessoas\": {\"teto\": -1, \"ate\": null, \"motivo\": \"abc\"}}",
        "{\"pessoas\": {\"teto\": 3, \"ate\": null, \"motivo\": \"\"}}",
        "{\"pessoas\": {\"teto\": 3, \"ate\": \"amanhã\", \"motivo\": \"abc\"}}",
    ] {
        let r = sqlx::query("update limites_clinica set limites = $1::jsonb where clinica_id = $2")
            .bind(ruim)
            .bind(c)
            .execute(&dono)
            .await;
        assert!(r.is_err(), "{ruim}");
    }

    // O painel vê as contas de todas, e nada além delas. A clínica só vê a exceção dela.
    let mut tx = dono.begin().await.unwrap();
    sqlx::query("set local role silvea_plataforma").execute(&mut *tx).await.unwrap();
    let n: i64 = sqlx::query_scalar(
        "select count(*) from limites_das_clinicas() where recurso = 'pessoas' and usado > 0",
    )
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    assert_eq!(n, 2);
    assert!(sqlx::query("select 1 from pacientes").execute(&mut *tx).await.is_err());
    let mut tx = b.app.tx_da_clinica(b.casas[1].id).await.unwrap();
    let n: i64 =
        sqlx::query_scalar("select count(*) from limites_clinica").fetch_one(&mut *tx).await.unwrap();
    assert_eq!(n, 0);
    drop(tx);
    let mut tx = b.app.tx_da_clinica(c).await.unwrap();
    assert!(sqlx::query("update limites_clinica set limites = '{}'").execute(&mut *tx).await.is_err());
}
