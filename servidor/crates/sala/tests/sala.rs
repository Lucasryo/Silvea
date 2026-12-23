#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode as S},
};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// Pedido sem sessão: a televisão da sala ou o celular de quem acabou de chegar.
async fn fora(
    b: &Banca,
    casa: usize,
    metodo: &str,
    rota: &str,
    corpo: Option<Value>,
    mais: &[(&str, &str)],
) -> (S, HeaderMap, Value) {
    let rotas: Router = sala::rotas().merge(documentos::rotas()).with_state(b.app.clone());
    let mut p = Request::builder()
        .method(metodo)
        .uri(rota)
        .header("host", format!("{}.localhost:8081", b.casas[casa].slug));
    for (k, v) in [("x-silvea", "1"), ("content-type", "application/json")].iter().chain(mais) {
        p = p.header(*k, *v);
    }
    let r = rotas
        .oneshot(p.body(corpo.map_or_else(Body::empty, |c| Body::from(c.to_string()))).unwrap())
        .await
        .unwrap();
    let (st, h) = (r.status(), r.headers().clone());
    (st, h, serde_json::from_slice(&to_bytes(r.into_body(), 1 << 20).await.unwrap()).unwrap_or(Value::Null))
}

/// Uma consulta agora, de Rosa Amaral, nascida em 2 de março de 1980.
async fn consulta(b: &Banca, n: usize, situacao: &str) -> Uuid {
    let (c, tipo, id) = (&b.casas[n], novo_id(), novo_id());
    sqlx::query("update pacientes set nome = 'Rósa Lima Amaral', nascimento = '1980-03-02' where id = $1")
        .bind(c.paciente)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query(
        "insert into tipos_atendimento (clinica_id, id, nome, duracao_min) values ($1, $2, 'Consulta', 30)",
    )
    .bind(c.id)
    .bind(tipo)
    .execute(&b.dono)
    .await
    .unwrap();
    sqlx::query(
        "insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, situacao, encaixe, criado_por, chegou_em) \
         select $1, $2, $3, $4, $5, $6, d, d + interval '30 minutes', $7, true, $8, case when $7 = 'chegou' then now() end \
         from (select (date_trunc('day', now() at time zone 'America/Sao_Paulo') + interval '12 hours') at time zone 'America/Sao_Paulo' as d) x",
    )
    .bind(c.id).bind(id).bind(c.paciente).bind(c.profissional).bind(c.sala).bind(tipo).bind(situacao).bind(c.pessoas[&Cargo::Recepcao].id)
    .execute(&b.dono).await.unwrap();
    id
}

async fn na_tv(b: &Banca, casa: usize, segredo: &str) -> (S, Value) {
    let (st, _, r) = fora(b, casa, "GET", "/tv", None, &[("x-tela", segredo)]).await;
    (st, r)
}

async fn liga(b: &Banca) -> (String, Uuid) {
    let (st, _, t) = fora(b, 0, "POST", "/tv", None, &[]).await;
    assert_eq!(st, S::CREATED);
    let segredo = t["segredo"].as_str().unwrap().to_owned();
    assert_eq!(na_tv(b, 0, &segredo).await.1["ligada"], false);
    let corpo = json!({ "codigo": t["codigo"], "nome": "Recepção" });
    // O código de uma clínica não liga tela na outra.
    assert_eq!(
        b.pede(1, Cargo::Recepcao, "POST", "/telas/ligar", Some(corpo.clone())).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    let (st, r) = b.pede(0, Cargo::Recepcao, "POST", "/telas/ligar", Some(corpo.clone())).await;
    assert_eq!(st, S::CREATED, "{r}");
    assert_eq!(
        b.pede(0, Cargo::Recepcao, "POST", "/telas/ligar", Some(corpo)).await.0,
        S::UNPROCESSABLE_ENTITY,
        "vale uma vez"
    );
    (segredo, serde_json::from_value(r["id"].clone()).unwrap())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chama_na_tela_so_com_primeiro_nome_e_volta_atras(dono: PgPool) {
    let b = Banca::nova(dono, sala::rotas()).await;
    let (segredo, tela) = liga(&b).await;
    let c = consulta(&b, 0, "marcado").await;
    let chama = json!({ "compromisso_id": c });
    let (st, r) = b.pede(0, Cargo::Recepcao, "POST", "/chamadas", Some(chama.clone())).await;
    assert_eq!((st, &r["erro"]["codigo"]), (S::CONFLICT, &json!("nao_chegou")), "{r}");
    sqlx::query("update compromissos set situacao = 'chegou', chegou_em = now() where id = $1")
        .bind(c)
        .execute(&b.dono)
        .await
        .unwrap();
    let (st, r) = b.pede(0, Cargo::Profissional, "POST", "/chamadas", Some(chama.clone())).await;
    assert_eq!(st, S::CREATED, "{r}");
    // Dois toques seguidos são uma chamada.
    let (_, r) = b.pede(0, Cargo::Recepcao, "POST", "/chamadas", Some(chama.clone())).await;
    assert_eq!(r["vezes"], 1);
    assert_eq!(b.pede(1, Cargo::Recepcao, "POST", "/chamadas", Some(chama)).await.0, S::NOT_FOUND);
    assert_eq!(
        b.pede(0, Cargo::Financeiro, "POST", "/chamadas", Some(json!({ "compromisso_id": c }))).await.0,
        S::FORBIDDEN
    );

    let (_, t) = na_tv(&b, 0, &segredo).await;
    assert_eq!(t["chamadas"][0]["nome"], "Rósa A.");
    assert!(!t.to_string().contains("Lima"), "nome inteiro não vai para a sala");
    assert_eq!(na_tv(&b, 1, &segredo).await.0, S::NOT_FOUND, "na clínica vizinha esta tela não existe");

    let muda = json!({ "versao": 1, "nome": "Recepção", "recado": "Café na mesa.", "so_o_primeiro": true });
    assert_eq!(
        b.pede(0, Cargo::Recepcao, "PATCH", &format!("/telas/{tela}"), Some(muda.clone())).await.0,
        S::OK
    );
    assert_eq!(
        b.pede(0, Cargo::Recepcao, "PATCH", &format!("/telas/{tela}"), Some(muda)).await.0,
        S::CONFLICT
    );
    let (_, t) = na_tv(&b, 0, &segredo).await;
    assert_eq!((&t["chamadas"][0]["nome"], &t["recado"]), (&json!("Rósa"), &json!("Café na mesa.")));

    let id = r["id"].as_str().unwrap();
    assert_eq!(
        b.pede(1, Cargo::Recepcao, "POST", &format!("/chamadas/{id}/tirar"), None).await.0,
        S::NOT_FOUND
    );
    assert_eq!(
        b.pede(0, Cargo::Recepcao, "POST", &format!("/chamadas/{id}/tirar"), None).await.0,
        S::NO_CONTENT
    );
    assert_eq!(na_tv(&b, 0, &segredo).await.1["chamadas"], json!([]));

    assert_eq!(
        b.pede(1, Cargo::Recepcao, "POST", &format!("/telas/{tela}/desligar"), None).await.0,
        S::NOT_FOUND
    );
    assert_eq!(
        b.pede(0, Cargo::Recepcao, "POST", &format!("/telas/{tela}/desligar"), None).await.0,
        S::NO_CONTENT
    );
    assert_eq!(na_tv(&b, 0, &segredo).await.0, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chega_pelo_codigo_da_tela_e_quem_erra_nao_descobre_nada(dono: PgPool) {
    let b = Banca::nova(dono, sala::rotas()).await;
    let (segredo, tela) = liga(&b).await;
    consulta(&b, 0, "confirmado").await;
    let porta = na_tv(&b, 0, &segredo).await.1["porta"].clone();
    let manda = async |casa: usize, porta: &Value, nome: &str, nasceu: &str| {
        let corpo = json!({ "tela": tela, "porta": porta, "nome": nome, "nascimento": nasceu });
        let (st, _, r) = fora(&b, casa, "POST", "/p/aqui", Some(corpo), &[]).await;
        (st, r)
    };
    let (st, errada) = manda(0, &porta, "Rosa", "1980-03-03").await;
    assert_eq!(st, S::UNPROCESSABLE_ENTITY);
    assert_eq!(
        manda(0, &porta, "Zilda", "1980-03-02").await.1,
        errada,
        "a mesma resposta para tudo que não bate"
    );
    assert_eq!(manda(1, &porta, "Rosa", "1980-03-02").await.1, errada);
    assert_eq!(
        manda(0, &json!("0000000000000000"), "Rosa", "1980-03-02").await.1["erro"]["codigo"],
        "porta_velha"
    );

    let (st, r) = manda(0, &porta, "rosa amaral", "1980-03-02").await;
    assert_eq!(st, S::OK, "{r}");
    // O link é o de chegada de sempre: abre com a data e marca a chegada.
    let link = r["link"].as_str().unwrap();
    let (st, h, _) =
        fora(&b, 0, "POST", "/p/abrir", Some(json!({ "nascimento": "1980-03-02" })), &[("x-link", link)])
            .await;
    assert_eq!(st, S::OK);
    let cookie = h["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned();
    let (st, _, r) = fora(&b, 0, "POST", "/p/chegada", None, &[("x-link", link), ("cookie", &cookie)]).await;
    assert_eq!(st, S::OK);
    assert_eq!((&r["situacao"], &r["chamado"]), (&json!("chegou"), &Value::Null));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_animal_chega_com_o_nome_dele_e_o_telefone_do_tutor(dono: PgPool) {
    let b = Banca::nova(dono, sala::rotas()).await;
    let (segredo, tela) = liga(&b).await;
    consulta(&b, 0, "confirmado").await;
    let (c, t) = (&b.casas[0], novo_id());
    sqlx::query("insert into tutores (clinica_id, id, nome, telefone) values ($1, $2, 'Otto Lemos', '(11) 90000-4321')")
        .bind(c.id).bind(t).execute(&b.dono).await.unwrap();
    sqlx::query("insert into animais (clinica_id, paciente_id, tutor_id, especie, nascimento_estimado) values ($1, $2, $3, 'cao', true)")
        .bind(c.id).bind(c.paciente).bind(t).execute(&b.dono).await.unwrap();
    let porta = na_tv(&b, 0, &segredo).await.1["porta"].clone();
    let manda = async |casa: usize, nome: &str, chave: Value| {
        let mut corpo = json!({ "tela": tela, "porta": porta, "nome": nome });
        corpo.as_object_mut().unwrap().extend(chave.as_object().unwrap().clone());
        let (st, _, r) = fora(&b, casa, "POST", "/p/aqui", Some(corpo), &[]).await;
        (st, r)
    };
    let fim = json!({ "telefone_final": "4321" });
    // Nem a data certa, nem o nome do tutor, nem outra clínica.
    for (casa, nome, chave) in [
        (0, "Rosa", json!({ "nascimento": "1980-03-02" })),
        (0, "Rosa", json!({ "telefone_final": "1234" })),
        (0, "Otto", fim.clone()),
        (1, "Rosa", fim.clone()),
    ] {
        let (st, r) = manda(casa, nome, chave).await;
        assert_eq!((st, &r["erro"]["codigo"]), (S::UNPROCESSABLE_ENTITY, &json!("nao_achei")), "{r}");
    }
    assert_eq!(manda(0, "Rosa", json!({})).await.1["erro"]["codigo"], "pedido_invalido");
    let (st, r) = manda(0, "rosa", fim.clone()).await;
    assert_eq!(st, S::OK, "{r}");
    let link = r["link"].as_str().unwrap();
    assert_eq!(fora(&b, 0, "POST", "/p/abrir", Some(fim), &[("x-link", link)]).await.0, S::OK);
}
