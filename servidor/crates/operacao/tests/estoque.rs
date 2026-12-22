#![allow(clippy::unwrap_used)]
use std::sync::Arc;

use apoio::{Banca, CARGOS};
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

fn codigo(r: &(S, Value)) -> (S, &str) {
    (r.0, r.1["erro"]["codigo"].as_str().unwrap_or(""))
}
async fn item(b: &Banca, casa: usize) -> Value {
    let c = json!({ "nome": "Gaze estéril", "unidade": "pacote", "unidades": "pacotes", "passo": 50 });
    let (st, i) = b.pede(casa, Cargo::Gerencia, "POST", "/estoque/itens", Some(c)).await;
    assert_eq!(st, S::CREATED, "{i}");
    i
}
async fn mexe(b: &Banca, c: Value) -> (S, Value) {
    b.pede(0, Cargo::Enfermagem, "POST", "/estoque/movimentos", Some(c)).await
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn da_entrada_a_contagem(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let i = item(&b, 0).await;
    let id = &i["id"];
    assert_eq!((&i["saldo"], &i["pedir"]), (&json!(0), &json!(true)));
    let entra = async |lote: &str, vence: &str, n: i64| {
        let c = json!({ "item_id": id, "tipo": "entrada", "quantidade": n, "lote": lote, "vence_em": vence });
        let (st, r) = mexe(&b, c).await;
        assert_eq!(st, S::CREATED, "{r}");
    };
    entra("B", "2036-01-01", 40).await;
    entra("A", "2035-01-01", 10).await;

    // Uso repetido por queda de rede conta uma vez, e sai do lote que vence primeiro.
    let uso = json!({ "id": novo_id(), "item_id": id, "tipo": "uso", "quantidade": 15, "destino": "Consultório 1" });
    let (st, r) = mexe(&b, uso.clone()).await;
    assert_eq!(st, S::CREATED, "{r}");
    assert_eq!(
        r["movimentos"],
        json!([{ "lote": "A", "quantidade": -10 }, { "lote": "B", "quantidade": -5 }])
    );
    assert_eq!((&r["saldo"], r["lotes"].as_array().unwrap().len()), (&json!(35), 1));
    let de_novo = mexe(&b, uso).await.1;
    assert_eq!((&de_novo["saldo"], &de_novo["movimentos"]), (&json!(35), &json!([])));
    let na_lista = b.pede(0, Cargo::Recepcao, "GET", "/estoque", None).await.1["itens"][0].clone();
    for k in ["saldo", "lotes", "uso_por_dia", "falta_dias", "acaba_em"] {
        assert_eq!(na_lista[k], r[k], "{k}: a conta da resposta é a do banco");
    }

    let demais = mexe(&b, json!({ "item_id": id, "tipo": "uso", "quantidade": 36 })).await;
    assert_eq!(codigo(&demais), (S::CONFLICT, "sem_saldo"));
    let sem = mexe(&b, json!({ "item_id": id, "tipo": "contagem", "quantidade": 30 })).await;
    assert_eq!(codigo(&sem), (S::UNPROCESSABLE_ENTITY, "falta_motivo"));
    let conta = json!({ "item_id": id, "tipo": "contagem", "quantidade": 30, "motivo": "Usaram sem anotar" });
    assert_eq!(mexe(&b, conta).await.1["saldo"], 30);
    let perda = json!({ "item_id": id, "tipo": "perda", "quantidade": 3, "motivo": "Estragou", "lote": "B" });
    assert_eq!(mexe(&b, perda).await.1["saldo"], 27);

    let rota = format!("/estoque/itens/{}/movimentos", id.as_str().unwrap());
    let m = b.pede(0, Cargo::Enfermagem, "GET", &rota, None).await.1;
    let q: Vec<i64> =
        m["itens"].as_array().unwrap().iter().map(|m| m["quantidade"].as_i64().unwrap()).collect();
    assert_eq!(q, [-3, -5, -5, -10, 10, 40]);
    assert_eq!(m["itens"][0]["por"], "Enfermagem");
    // Perda e acerto entram no histórico geral; entrada e uso já são histórico.
    let n: i64 = sqlx::query_scalar(
        "select count(*) from auditoria where alvo = 'estoque' and acao in ('perda','contagem')",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(n, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lote_vencido_nao_sai(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let i = item(&b, 0).await;
    let c = json!({ "item_id": i["id"], "tipo": "entrada", "quantidade": 20, "lote": "V", "vence_em": "2036-01-01" });
    mexe(&b, c).await;
    sqlx::query("update estoque_lotes set vence_em = current_date - 2").execute(&b.dono).await.unwrap();
    let uso =
        |lote: Option<&str>| json!({ "item_id": i["id"], "tipo": "uso", "quantidade": 1, "lote": lote });
    assert_eq!(codigo(&mexe(&b, uso(None)).await), (S::CONFLICT, "sem_saldo"));
    assert_eq!(codigo(&mexe(&b, uso(Some("V"))).await), (S::CONFLICT, "lote_vencido"));
    let l = b.pede(0, Cargo::Enfermagem, "GET", "/estoque", None).await.1["itens"][0].clone();
    assert_eq!(
        (&l["saldo"], &l["vencido"], &l["lotes"][0]["vencido"]),
        (&json!(0), &json!(20), &json!(true))
    );
    let joga = json!({ "item_id": i["id"], "tipo": "perda", "quantidade": 20, "motivo": "Venceu" });
    assert_eq!(mexe(&b, joga).await.1["vencido"], 0);
}

/// Trinta usos juntos de um estoque de vinte: passam vinte, e o saldo termina em zero, nunca abaixo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn usos_ao_mesmo_tempo_nao_deixam_negativo(dono: PgPool) {
    let b = Arc::new(Banca::com_motor(dono, operacao::rotas(), operacao::area()).await);
    let id = item(&b, 0).await["id"].clone();
    for (lote, n) in [("A", 7), ("B", 13)] {
        mexe(&b, json!({ "item_id": id, "tipo": "entrada", "quantidade": n, "lote": lote })).await;
    }
    let usos: Vec<_> = (0..30)
        .map(|_| {
            let (b, c) = (b.clone(), json!({ "item_id": id, "tipo": "uso", "quantidade": 1 }));
            tokio::spawn(async move { mexe(&b, c).await })
        })
        .collect();
    let mut deu = 0;
    for u in usos {
        let r = u.await.unwrap();
        if r.0 == S::CREATED {
            deu += 1;
        } else {
            assert_eq!(codigo(&r), (S::CONFLICT, "sem_saldo"));
        }
    }
    let (saldo, menor): (i64, i32) =
        sqlx::query_as("select sum(saldo), min(saldo) from estoque_lotes").fetch_one(&b.dono).await.unwrap();
    assert_eq!((deu, saldo, menor), (20, 0, 0));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn servidor_nao_escreve_saldo(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let id = item(&b, 0).await["id"].clone();
    mexe(&b, json!({ "item_id": id, "tipo": "entrada", "quantidade": 5 })).await;
    for sql in [
        "update estoque_lotes set saldo = 99",
        "delete from estoque_movimentos",
        "update estoque_movimentos set quantidade = 1",
        "insert into estoque_lotes (clinica_id, id, item_id, lote, saldo) select clinica_atual(), gen_random_uuid(), id, 'x', 9 from estoque_itens",
    ] {
        let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
        assert!(sqlx::query(sql).execute(&mut *tx).await.is_err(), "{sql}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn vizinho_permissao_e_modulo(dono: PgPool) {
    let b = Banca::com_motor(dono, operacao::rotas(), operacao::area()).await;
    let i = item(&b, 1).await;
    let (rota, muda) =
        (format!("/estoque/itens/{}", i["id"].as_str().unwrap()), json!({ "versao": 1, "passo": 10 }));
    assert_eq!(b.pede(0, Cargo::Gerencia, "PATCH", &rota, Some(muda.clone())).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Cargo::Gerencia, "GET", &format!("{rota}/movimentos"), None).await.0, S::NOT_FOUND);
    let c = json!({ "item_id": i["id"], "tipo": "entrada", "quantidade": 1 });
    assert_eq!(mexe(&b, c).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(0, Cargo::Gerencia, "GET", "/estoque", None).await.1["itens"], json!([]));
    let novo = json!({ "nome": "Luva M", "unidade": "caixa", "unidades": "caixas" });
    for c in CARGOS.into_iter().filter(|c| *c != Cargo::Gerencia) {
        assert_eq!(b.pede(0, c, "POST", "/estoque/itens", Some(novo.clone())).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(1, c, "PATCH", &rota, Some(muda.clone())).await.0, S::FORBIDDEN);
    }
    let (st, m) = b.pede(1, Cargo::Gerencia, "PATCH", &rota, Some(muda.clone())).await;
    assert_eq!((st, &m["passo"], &m["versao"]), (S::OK, &json!(10), &json!(2)));
    assert_eq!(
        codigo(&b.pede(1, Cargo::Gerencia, "PATCH", &rota, Some(muda)).await),
        (S::CONFLICT, "versao_antiga")
    );
    let igual = json!({ "nome": "GAZE ESTERIL", "unidade": "a", "unidades": "b" });
    assert_eq!(
        codigo(&b.pede(1, Cargo::Gerencia, "POST", "/estoque/itens", Some(igual)).await),
        (S::CONFLICT, "nome_repetido")
    );

    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select id, unnest('{estoque,recados}'::text[]), 'desligado' from clinicas")
        .execute(&b.dono).await.unwrap();
    b.app.esquece_modulos(b.casas[0].id).await;
    for rota in ["/estoque", "/recados", "/tarefas", "/passagem", "/mural"] {
        assert_eq!(
            codigo(&b.pede(0, Cargo::Gerencia, "GET", rota, None).await),
            (S::FORBIDDEN, "modulo_desligado"),
            "{rota}"
        );
    }
}
