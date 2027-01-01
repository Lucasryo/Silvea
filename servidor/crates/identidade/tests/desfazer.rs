#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

const G: Cargo = Cargo::Gerencia;

async fn banca(dono: PgPool) -> Banca {
    Banca::com_motor(dono, identidade::rotas(), identidade::area()).await
}
async fn versao(b: &Banca, id: Uuid) -> i32 {
    sqlx::query_scalar("select versao from usuarios where id = $1").bind(id).fetch_one(&b.dono).await.unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn equipe_volta_com_pin_e_a_pessoa_entra_de_novo(dono: PgPool) {
    let b = banca(dono).await;
    let bia = b.casas[0].pessoas[&Cargo::Recepcao].id;
    let r = format!("/equipe/{bia}");
    b.vai_e_volta(G, "PATCH", &r, json!({ "versao": versao(&b, bia).await, "cargo": "Financeiro" })).await;
    b.vai_e_volta(G, "PATCH", &r, json!({ "versao": versao(&b, bia).await, "nome": "Bia Moura" })).await;
    b.pede(0, G, "PATCH", &r, Some(json!({ "versao": versao(&b, bia).await, "ativo": false }))).await;
    let desligou = b.passo(0).await;
    let v = b.pede(0, G, "GET", &format!("/passos/{desligou}/desfazer"), None).await.1;
    assert_eq!(
        (&v["pode"], &v["pede"]["pin"], &v["peso"]),
        (&json!(true), &json!(true), &json!("forte")),
        "{v}"
    );
    assert!(!v.to_string().contains("argon2"));
    let (st, v) = b.volta(0, G, desligou, "desfazer").await;
    assert_eq!(st, S::OK, "{v}");
    let (ativo, sessoes): (bool, i64) = sqlx::query_as(
        "select ativo, (select count(*) from sessoes where usuario_id = $1) from usuarios where id = $1",
    )
    .bind(bia)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!((ativo, sessoes), (true, 0), "volta a ter acesso, e entra de novo");

    let nova = json!({ "id": novo_id(), "nome": "Lia Prado", "email": "lia@lumiar.exemplo", "cargo": "Recepcao", "senha": "uma frase boa" });
    b.vai_e_volta(G, "POST", "/equipe", nova).await;
    let guardado: i64 = sqlx::query_scalar(
        "select count(*) from passo_linhas where antes::text || depois::text ~ 'argon2|_hash'",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(guardado, 0, "segredo não vai para o diário");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ninguem_volta_o_proprio_acesso_nem_o_da_gerencia(dono: PgPool) {
    let b = banca(dono).await;
    let bia = b.casas[0].pessoas[&Cargo::Recepcao].id;
    let muda = json!({ "versao": versao(&b, bia).await, "mais": ["GerenciarUsuarios", "DesfazerDosOutros"] });
    let (st, v) = b.pede(0, G, "PATCH", &format!("/equipe/{bia}"), Some(muda)).await;
    assert_eq!(st, S::OK, "{v}");
    let passo = b.passo(0).await;
    let (token, resumo) = nucleo::sessao::novo_token().unwrap();
    sqlx::query("insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $2, $3, now() + interval '1 hour')")
        .bind(b.casas[0].id).bind(resumo.as_slice()).bind(bia).execute(&b.dono).await.unwrap();
    let v = b.pede_com("lumiar", Some(&token), "GET", &format!("/passos/{passo}/desfazer"), None).await.1;
    assert_eq!(
        (&v["pode"], &v["por_que_nao"]),
        (&json!(false), &json!("Peça a outra pessoa para mudar o seu acesso.")),
        "{v}"
    );
    // Mexeram em gerente: quem só cuida da equipe não volta.
    let paula = b.casas[0].pessoas[&Cargo::Enfermagem].id;
    let muda = json!({ "versao": versao(&b, paula).await, "cargo": "Gerencia" });
    assert_eq!(b.pede(0, G, "PATCH", &format!("/equipe/{paula}"), Some(muda)).await.0, S::OK);
    let passo = b.passo(0).await;
    let v = b.pede_com("lumiar", Some(&token), "GET", &format!("/passos/{passo}/desfazer"), None).await.1;
    assert_eq!(
        (&v["pode"], &v["por_que_nao"]),
        (&json!(false), &json!("Só a gerência muda o acesso de quem cuida da equipe.")),
        "{v}"
    );
    // A vizinha não vê nem o passo.
    assert_eq!(b.pede(1, G, "GET", &format!("/passos/{passo}/desfazer"), None).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn modulo(dono: PgPool) {
    let b = banca(dono).await;
    let liga = json!({ "estado": "ligado", "versao": 0 });
    let v = b.vai_e_volta(G, "PUT", "/modulos/infusao", liga.clone()).await.1;
    assert!(v["volta"][0].as_str().unwrap().contains("padrão"), "{v}");
}

/// Quem lê o histórico vê de quanto para quanto, com o nome do módulo e do acesso.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_historico_diz_o_que_mudou(dono: PgPool) {
    let b = banca(dono).await;
    let bia = b.casas[0].pessoas[&Cargo::Recepcao].id;
    let c = json!({ "versao": versao(&b, bia).await, "cargo": "Financeiro", "mais": ["EditarAgenda"] });
    let (st, v) = b.pede(0, G, "PATCH", &format!("/equipe/{bia}"), Some(c)).await;
    assert!(st.is_success(), "{v}");
    let c = json!({ "estado": "desligado", "versao": 0 });
    let (st, v) = b.pede(0, G, "PUT", "/modulos/recados", Some(c)).await;
    assert!(st.is_success(), "{v}");
    for rota in ["/auditoria", "/passos?todos=true"] {
        let l = b.pede(0, G, "GET", rota, None).await.1;
        let campo = if rota == "/auditoria" { "mudanca" } else { "detalhe" };
        let ditos: Vec<&str> =
            l["itens"].as_array().unwrap().iter().filter_map(|i| i[campo].as_str()).collect();
        assert_eq!(ditos.len(), 2, "{rota}: {l}");
        assert!(ditos[0].contains("ecados: desligado"), "{rota}: {ditos:?}");
        assert_eq!(ditos[1], "Cargo: Recepção para Financeiro. Ganhou: Marcar e remarcar", "{rota}");
    }
    // O vizinho não vê nada disto.
    let l = b.pede(1, G, "GET", "/auditoria", None).await.1;
    assert!(!l.to_string().contains("Marcar e remarcar"), "{l}");
}

/// O antes e o depois de cada linha vencem em dois anos. O passo fica, com quem e quando, e quem tenta desfazer ouve por
/// que não dá. O que ainda está no prazo, ninguém apaga, nem a própria limpeza.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_desfazer_vence_em_dois_anos_e_o_registro_fica(dono: PgPool) {
    let b = banca(dono).await;
    let bia = b.casas[0].pessoas[&Cargo::Recepcao].id;
    let r = format!("/equipe/{bia}");
    for nome in ["Bia Moura", "Bia M. Moura"] {
        let muda = json!({ "versao": versao(&b, bia).await, "nome": nome });
        assert_eq!(b.pede(0, G, "PATCH", &r, Some(muda)).await.0, S::OK);
    }
    let novo = b.passo(0).await;
    let conta = async |de: &str| -> Vec<i64> {
        let q = format!(
            "select count(*) filter (where {de} = '{novo}') || ',' || count(*) filter (where {de} <> '{novo}') from "
        );
        let mut l = Vec::new();
        for t in ["passo_linhas", "passo_sobre"] {
            let t: String =
                sqlx::query_scalar(sqlx::AssertSqlSafe(format!("{q}{t}"))).fetch_one(&b.dono).await.unwrap();
            l.extend(t.split(',').map(|n| n.parse::<i64>().unwrap()));
        }
        l
    };
    let velho: Uuid = sqlx::query_scalar("select id from passos where id <> $1")
        .bind(novo)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    // O passo de antes passa a ser de dois anos e um dia atrás. O número dele começa pela hora.
    let antigo: Uuid = sqlx::query_scalar(
        "select (lpad(to_hex((extract(epoch from now() - interval '2 years 1 day') * 1000)::bigint), 12, '0') || right(replace($1::text, '-', ''), 20))::uuid",
    )
    .bind(velho)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "alter table passo_linhas disable trigger user; alter table passos disable trigger user; \
         update passos set id = '{antigo}', quando = now() - interval '2 years 1 day' where id = '{velho}'; \
         update passo_linhas set passo_id = '{antigo}' where passo_id = '{velho}'; \
         update passo_sobre set passo_id = '{antigo}' where passo_id = '{velho}'; \
         alter table passo_linhas enable trigger user; alter table passos enable trigger user"
    )))
    .execute(&b.dono)
    .await
    .unwrap();
    let antes = conta("passo_id").await;
    assert!(antes.iter().all(|n| *n > 0), "{antes:?}");
    let registros = "select count(*) from auditoria";
    let auditoria: i64 = sqlx::query_scalar(registros).fetch_one(&b.dono).await.unwrap();

    let esvazia =
        async || sqlx::query_scalar::<_, i32>("select esvazia_passos(500)").fetch_one(&b.dono).await.unwrap();
    assert_eq!((esvazia().await, esvazia().await), (1, 0));
    assert_eq!(conta("passo_id").await, [antes[0], 0, antes[2], 0], "só o vencido saiu");
    assert_eq!(sqlx::query_scalar::<_, i64>(registros).fetch_one(&b.dono).await.unwrap(), auditoria);
    let v = b.pede(0, G, "GET", &format!("/passos/{antigo}/desfazer"), None).await.1;
    assert!(v["pode"] == false && v["por_que_nao"].as_str().unwrap().contains("dois anos"), "{v}");
    let v = b.pede(0, G, "GET", &format!("/passos/{novo}/desfazer"), None).await.1;
    assert_eq!(v["pode"], true, "{v}");

    // Nem com o sinal da limpeza o que está no prazo sai.
    let r = sqlx::raw_sql(
        "begin; select set_config('app.limpa_passos', 'sim', true); delete from passo_linhas; commit",
    )
    .execute(&b.dono)
    .await;
    assert!(r.unwrap_err().to_string().contains("não pode ser alterado"));
}

/// A prévia de um passo que é a volta de outro confere a permissão do primeiro antes de dizer nome ou assunto.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_volta_de_um_passo_pede_a_permissao_do_primeiro(dono: PgPool) {
    let b = banca(dono).await;
    let bia = b.casas[0].pessoas[&Cargo::Financeiro].id;
    b.pede(
        0,
        G,
        "PATCH",
        &format!("/equipe/{bia}"),
        Some(json!({ "versao": versao(&b, bia).await, "nome": "Nico Tavares" })),
    )
    .await;
    let fez = b.passo(0).await;
    assert_eq!(b.volta(0, G, fez, "desfazer").await.0, S::OK);
    let desfez = b.passo(0).await;
    assert_eq!(b.volta(0, G, fez, "refazer").await.0, S::OK);
    let refez = b.passo(0).await;
    for passo in [fez, desfez, refez] {
        for ida in ["desfazer", "refazer"] {
            let (s, v) = b.pede(0, Cargo::Recepcao, "GET", &format!("/passos/{passo}/{ida}"), None).await;
            assert_eq!(s, S::FORBIDDEN, "{ida}: {v}");
            assert!(!v.to_string().contains("Nico"), "{v}");
        }
        assert_eq!(b.pede(0, G, "GET", &format!("/passos/{passo}/desfazer"), None).await.0, S::OK);
    }
}
