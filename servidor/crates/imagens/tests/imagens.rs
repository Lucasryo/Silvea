//! Do aparelho ao prontuário: a Ponte pareia e entrega, a imagem acha o dono ou espera, e a equipe abre, mede e volta
//! atrás. Os arquivos são montados aqui mesmo, com nomes de mentira.

#![allow(clippy::unwrap_used)]

mod fabrica;

use apoio::{Banca, PIN};
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode as S, header},
};
use fabrica::{CRU, Exame, ultrassom};
use nucleo::permissao::Cargo::{
    self, Enfermagem as E, Financeiro as F, Gerencia as G, Profissional as P, Recepcao as R,
};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use sqlx::PgPool;
use tower::ServiceExt as _;

async fn banca(dono: PgPool) -> Banca {
    let b =
        Banca::com_motor(dono, imagens::rotas().merge(imagens::rotas_de_arquivo()), imagens::area()).await;
    b.atende(&["medica"]).await;
    roda(&b, "insert into modulos_clinica (clinica_id, modulo, estado) select id, 'imagens', 'ligado' from clinicas").await;
    roda(&b, "update pacientes set nascimento = '1968-03-12'").await;
    b
}
async fn roda(b: &Banca, sql: &'static str) -> u64 {
    sqlx::query(sql).execute(&b.dono).await.unwrap().rows_affected()
}
async fn faz(b: &Banca, c: Cargo, m: &str, r: &str, v: Value) -> Value {
    let (st, v) = b.pede(0, c, m, r, Some(v)).await;
    assert!(st.is_success(), "{m} {r}: {st} {v}");
    v
}
async fn ve(b: &Banca, c: Cargo, r: &str) -> Value {
    let (st, v) = b.pede(0, c, "GET", r, None).await;
    assert_eq!(st, S::OK, "{r}: {v}");
    v
}
async fn erro(b: &Banca, n: usize, c: Cargo, m: &str, r: &str, v: Value) -> (u16, String) {
    let (st, v) = b.pede(n, c, m, r, Some(v)).await;
    (st.as_u16(), v["erro"]["codigo"].as_str().unwrap_or_default().to_owned())
}
fn t(v: &Value) -> String {
    v.as_str().unwrap().to_owned()
}

/// Um pedido como a Ponte faz: sem cookie, com a chave.
async fn ponte(b: &Banca, slug: &str, chave: &str, m: &str, r: &str, corpo: Vec<u8>) -> (S, Value) {
    let p = Request::builder()
        .method(m)
        .uri(r)
        .header(header::HOST, format!("{slug}.localhost:8081"))
        .header(header::AUTHORIZATION, format!("Bearer {chave}"))
        .header(header::CONTENT_LENGTH, corpo.len())
        .header(
            header::CONTENT_TYPE,
            if corpo.starts_with(b"{") { "application/json" } else { "application/dicom" },
        );
    let r = b.rotas.clone().oneshot(p.body(Body::from(corpo)).unwrap()).await.unwrap();
    let st = r.status();
    let c = to_bytes(r.into_body(), 1 << 24).await.unwrap();
    (st, serde_json::from_slice(&c).unwrap_or(Value::Null))
}
async fn pareia(b: &Banca, n: usize) -> String {
    let (st, c) = b.pede(n, G, "POST", "/imagens/pontes/codigo", Some(json!({ "pin": PIN }))).await;
    assert_eq!(st, S::CREATED, "{c}");
    let corpo = json!({ "codigo": c["codigo"], "maquina": "RECEPCAO-01", "versao": "0.1.0" });
    let (st, v) = ponte(b, b.casas[n].slug, "", "POST", "/ponte/parear", corpo.to_string().into()).await;
    assert_eq!(st, S::CREATED, "{v}");
    t(&v["chave"])
}
fn hexa(b: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(b).iter().fold(String::new(), |mut s, x| {
        write!(s, "{x:02x}").unwrap();
        s
    })
}
async fn manda(b: &Banca, chave: &str, corpo: &[u8], mais: &str) -> (S, Value) {
    let r = format!("/ponte/instancias/{}?origem=dicom&aparelho=US_SALA1{mais}", hexa(corpo));
    ponte(b, "lumiar", chave, "PUT", &r, corpo.to_vec()).await
}
async fn pede(b: &Banca) -> Value {
    let r = format!("/pacientes/{}/imagens/pedidos", b.casas[0].paciente);
    let v = json!({ "modalidade": "US", "descricao": "Abdome total", "indicacao": "Dor à direita" });
    faz(b, P, "POST", &r, v).await
}

/// O erro de uma rede não gasta a vez de outra, e parear certo não gasta a de ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_rede_tem_a_sua_conta_para_parear(dono: PgPool) {
    let b = banca(dono).await;
    let tenta = async |rede: &str, codigo: &str| {
        let corpo = json!({ "codigo": codigo, "maquina": "X", "versao": "1" }).to_string();
        let p = Request::builder()
            .method("POST")
            .uri("/ponte/parear")
            .header(header::HOST, "lumiar.localhost:8081")
            .header(header::CONTENT_TYPE, "application/json")
            .header("x-real-ip", rede);
        b.rotas.clone().oneshot(p.body(Body::from(corpo)).unwrap()).await.unwrap().status()
    };
    let mut ultimo = S::OK;
    for _ in 0..25 {
        ultimo = tenta("203.0.113.7", "AAAABBBB").await;
    }
    // O minuto pode virar no meio, então a volta tem mais que o dobro do que cabe.
    assert_eq!(ultimo, S::TOO_MANY_REQUESTS);
    for _ in 0..12 {
        let c = faz(&b, G, "POST", "/imagens/pontes/codigo", json!({ "pin": PIN })).await;
        assert_eq!(tenta("198.51.100.4", &t(&c["codigo"])).await, S::CREATED);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn parear_bater_e_cortar(dono: PgPool) {
    let b = banca(dono).await;
    let slug = "lumiar";
    let par = |c: &str| json!({ "codigo": c, "maquina": "X", "versao": "1" }).to_string().into_bytes();
    let (st, v) = ponte(&b, slug, "", "POST", "/ponte/parear", par("AAAABBBB")).await;
    assert_eq!((st, &v["erro"]["codigo"]), (S::UNPROCESSABLE_ENTITY, &json!("codigo_invalido")));
    let c = faz(&b, G, "POST", "/imagens/pontes/codigo", json!({ "pin": PIN })).await;
    let c = t(&c["codigo"]);
    assert_eq!(c.len(), 8);
    // Na clínica do lado o mesmo código não existe.
    let (st, _) = ponte(&b, "aroeira", "", "POST", "/ponte/parear", par(&c)).await;
    assert_eq!(st, S::UNPROCESSABLE_ENTITY);
    // Minúsculo e com espaço, como a pessoa digita.
    let digitado = format!("{} {}", c[..4].to_lowercase(), &c[4..]);
    let (st, v) = ponte(&b, slug, "", "POST", "/ponte/parear", par(&digitado)).await;
    assert_eq!((st, &v["clinica"]["nome"]), (S::CREATED, &json!("lumiar")));
    let chave = t(&v["chave"]);
    assert!(chave.starts_with("slp_") && v["ponte_id"].is_string());
    let (st, _) = ponte(&b, slug, "", "POST", "/ponte/parear", par(&c)).await;
    assert_eq!(st, S::UNPROCESSABLE_ENTITY, "o código serve uma vez");

    let id = uuid::Uuid::now_v7();
    faz(
        &b,
        G,
        "PUT",
        &format!("/imagens/pacs/{id}"),
        json!({ "nome": "Arquivo", "ae": "PACS", "endereco": "192.168.0.9", "porta": 104 }),
    )
    .await;
    let bate = json!({
        "versao": "0.1.0", "maquina": "RECEPCAO-01", "fila": 2, "mais_velha_em": "2026-12-21T10:00:00Z",
        "escuta": { "ae": "SILVEA", "porta": 11112, "ip": "192.168.0.4" },
        "aparelhos": [{ "ae": "US_SALA1", "ip": "192.168.0.20", "visto_em": "2026-12-21T10:00:00Z", "recebidos": 0, "erro": "Este aparelho ainda não foi aceito." }],
        "pacs": [{ "id": id, "certo": false, "erro": "Não respondeu." }],
    });
    let (st, v) = ponte(&b, slug, &chave, "POST", "/ponte/batida", bate.to_string().into()).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(v["config"]["aparelhos"][0]["aceito"], false);
    assert_eq!(v["config"]["pacs"][0]["porta"], 104);
    assert_eq!((v["config"]["guarda_dias"].as_i64(), v["pedidos"].as_array().unwrap().len()), (Some(30), 0));
    let versao = v["lista_versao"].clone();

    // O aparelho novo aparece esperando, e a gerência aceita e testa.
    let l = ve(&b, G, "/imagens/aparelhos").await;
    let a = &l["aparelhos"][0];
    assert_eq!((&a["situacao"], &l["pontes"][0]["fila"]), (&json!("esperando"), &json!(2)));
    let r = format!("/imagens/aparelhos/{}", t(&a["id"]));
    let l = faz(&b, G, "PATCH", &r, json!({ "versao": 1, "situacao": "aceito", "nome": "Ultrassom da sala 1", "modalidade": "us", "sala_id": b.casas[0].sala })).await;
    assert_eq!(
        (&l["aparelhos"][0]["situacao"], &l["aparelhos"][0]["modalidade"]),
        (&json!("aceito"), &json!("US"))
    );
    assert_eq!(l["aparelhos"][0]["ip"], "192.168.0.20", "aceitar prende ao endereço de onde ele falou");
    // Sem endereço, qualquer máquina com aquele nome entraria: só passa se alguém disser que é isso mesmo.
    let solto = json!({ "ae": "SOLTO", "nome": "Sem endereço" });
    assert_eq!(erro(&b, 0, G, "POST", "/imagens/aparelhos", solto.clone()).await.1, "sem_endereco");
    assert_eq!(erro(&b, 0, G, "PATCH", &r, json!({ "versao": 2, "ip": null })).await.1, "sem_endereco");
    let mut solto = solto;
    solto["qualquer_endereco"] = json!(true);
    let l = faz(&b, G, "POST", "/imagens/aparelhos", solto).await;
    let x = l["aparelhos"].as_array().unwrap().iter().find(|x| x["ae"] == "SOLTO").unwrap().clone();
    assert_eq!((&x["ip"], &x["situacao"]), (&Value::Null, &json!("aceito")));
    // Dar outro nome a quem já entrou assim não cobra o endereço de novo.
    let x = format!("/imagens/aparelhos/{}", t(&x["id"]));
    faz(&b, G, "PATCH", &x, json!({ "versao": 1, "nome": "Portátil" })).await;
    faz(&b, G, "DELETE", &x, json!({})).await;
    assert_eq!(erro(&b, 0, G, "PATCH", &r, json!({ "versao": 1, "nome": "Outro" })).await.0, 409);
    faz(&b, G, "POST", "/imagens/testar", json!({ "tipo": "aparelho", "alvo_id": a["id"] })).await;
    faz(&b, G, "POST", "/imagens/testar", json!({ "tipo": "aparelho", "alvo_id": a["id"] })).await;
    let p = pede(&b).await;
    let (_, v) = ponte(&b, slug, &chave, "POST", "/ponte/batida", bate.to_string().into()).await;
    assert_eq!(v["config"]["aparelhos"][0]["aceito"], true);
    assert_eq!(v["pedidos"].as_array().unwrap().len(), 1, "pedir duas vezes seguidas é o mesmo teste");
    assert_ne!(v["lista_versao"], versao, "o pedido novo muda a lista");
    let r = format!("/ponte/pedidos/{}", t(&v["pedidos"][0]["id"]));
    for texto in ["Respondeu em 12 ms.", "outra"] {
        let c = json!({ "certo": true, "texto": texto }).to_string();
        assert_eq!(ponte(&b, slug, &chave, "POST", &r, c.into()).await.0, S::NO_CONTENT);
    }
    let l = ve(&b, G, "/imagens/aparelhos").await;
    assert_eq!(l["aparelhos"][0]["teste"]["texto"], "Respondeu em 12 ms.");

    // A lista de trabalho leva o mínimo.
    let (st, v) = ponte(&b, slug, &chave, "GET", "/ponte/lista", vec![]).await;
    let i = &v["itens"][0];
    assert_eq!((st, &i["acesso"], &i["pedido_id"]), (S::OK, &p["acesso"], &p["id"]));
    assert_eq!(
        (&i["paciente"]["nome"], &i["paciente"]["nascimento"]),
        (&json!("Nair Coelho"), &json!("1968-03-12"))
    );
    assert!(!v.to_string().contains("Dor"), "a indicação é do prontuário");
    let (_, v) = ponte(&b, slug, &chave, "GET", "/ponte/lista?dia=2020-01-01", vec![]).await;
    assert_eq!(v["itens"].as_array().unwrap().len(), 0);

    // A chave de uma clínica não abre a outra, e cortada para na hora.
    assert_eq!(ponte(&b, "aroeira", &chave, "GET", "/ponte/lista", vec![]).await.0, S::UNAUTHORIZED);
    let r = format!("/imagens/pontes/{}/cortar", t(&l["pontes"][0]["id"]));
    assert_eq!(erro(&b, 1, G, "POST", &r, json!({ "motivo": "Computador trocado" })).await.0, 404);
    faz(&b, G, "POST", &r, json!({ "motivo": "Computador trocado" })).await;
    let (st, v) = ponte(&b, slug, &chave, "POST", "/ponte/batida", bate.to_string().into()).await;
    assert_eq!((st, &v["erro"]["codigo"]), (S::UNAUTHORIZED, &json!("chave_invalida")));
    assert_eq!(
        erro(&b, 0, G, "POST", "/imagens/testar", json!({ "tipo": "aparelho", "alvo_id": a["id"] })).await.1,
        "ponte_fora"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_numero_do_pedido_acha_a_ficha(dono: PgPool) {
    let b = banca(dono).await;
    let chave = pareia(&b, 0).await;
    let p = pede(&b).await;
    let (acesso, ficha) = (t(&p["acesso"]), format!("/pacientes/{}/imagens", b.casas[0].paciente));
    assert_eq!(ve(&b, P, &ficha).await["pedidos"][0]["descricao"], "Abdome total");
    let certo = Exame { acesso: &acesso, quadros: 3, ..Exame::default() };
    let x = ultrassom(&certo, CRU);
    let (st, v) = manda(&b, &chave, &x, "").await;
    assert_eq!((st, &v["casou"]), (S::CREATED, &json!(true)), "{v}");
    let (st, de_novo) = manda(&b, &chave, &x, "").await;
    assert_eq!((st, &de_novo["id"], &de_novo["casou"]), (S::OK, &v["id"], &json!(true)));
    let l = ve(&b, P, &ficha).await;
    assert_eq!(l["pedidos"].as_array().unwrap().len(), 0, "o pedido foi atendido");
    let e = &l["estudos"][0];
    assert_eq!(
        (&e["casou"], &e["descricao"], &e["quadros"]),
        (&json!("sozinho"), &json!("Abdome total"), &json!(3))
    );
    assert_eq!(e["capa"]["dados"]["mini"]["w"], 64);

    // A segunda imagem do mesmo exame entra no mesmo lugar.
    let y = ultrassom(&Exame { instancia: "2.25.2002", ..certo.clone() }, CRU);
    assert_eq!(manda(&b, &chave, &y, "").await.0, S::CREATED);
    let id = t(&e["id"]);
    let um = ve(&b, P, &format!("/imagens/estudos/{id}")).await;
    assert_eq!(um["series"][0]["imagens"].as_array().unwrap().len(), 2);
    assert_eq!(um["paciente"]["nome"], "Nair Coelho");

    // O visor lê só o quadro que quer, e bate byte a byte.
    let i = &um["series"][0]["imagens"][0];
    let (onde, tam) = (i["dados"]["pixels"][0].as_u64().unwrap(), i["dados"]["pixels"][1].as_u64().unwrap());
    let de = onde + tam;
    let r = format!("/imagens/instancias/{}/arquivo", t(&i["id"]));
    let (st, h, c) = b.pede_arquivo(0, P, "GET", &format!("{r}?de={de}&n={tam}"), vec![]).await;
    let (a, z) = (usize::try_from(de).unwrap(), usize::try_from(de + tam).unwrap());
    assert_eq!((st, &c[..]), (S::OK, &x[a..z]));
    assert_eq!(h[header::CONTENT_LENGTH], tam.to_string());
    let (_, h, c) = b.pede_arquivo(0, P, "GET", &r, vec![]).await;
    assert_eq!((c == x, h[header::CONTENT_TYPE].to_str().unwrap()), (true, "application/dicom"));
    assert_eq!(
        b.pede_arquivo(0, P, "GET", &format!("{r}?de=99999999"), vec![]).await.0,
        S::UNPROCESSABLE_ENTITY
    );

    // O aparelho guardou o número do pedido e entrou outra pessoa: não casa, e diz por quê.
    for (n, outro) in [
        ("o nome", Exame { nome: "LIMA^PEDRO", instancia: "2.25.9", ..certo.clone() }),
        ("o nascimento", Exame { nascimento: "19900101", instancia: "2.25.10", ..certo.clone() }),
    ] {
        let (st, v) = manda(&b, &chave, &ultrassom(&outro, CRU), "").await;
        assert_eq!((st, &v["casou"]), (S::CREATED, &json!(false)), "{n}: {v}");
    }
    let l = ve(&b, P, "/imagens/sem-dono").await;
    assert_eq!(l["total"], 2, "{l}");
    assert!(t(&l["itens"][0]["duvida"]).starts_with("Traz o número de um pedido"));
    assert_eq!(ve(&b, P, &ficha).await["estudos"].as_array().unwrap().len(), 1);
}

/// O mesmo toque duas vezes ao mesmo tempo, ou uma gravação que esperou demais por outra: a resposta manda a tela tentar
/// de novo, que é o que ela faz sozinha, e não diz que falhou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dois_toques_juntos_fazem_um_pedido_so(dono: PgPool) {
    let b = banca(dono).await;
    let r = format!("/pacientes/{}/imagens/pedidos", b.casas[0].paciente);
    let corpo = json!({ "id": nucleo::novo_id(), "modalidade": "US", "descricao": "Abdome total" });
    let toca = || b.pede(0, P, "POST", &r, Some(corpo.clone()));
    let segura = async || {
        let mut tx = b.dono.begin().await.unwrap();
        sqlx::query("lock table imagem_pedidos in share mode").execute(&mut *tx).await.unwrap();
        tx
    };
    let solta = async |tx: sqlx::Transaction<'_, sqlx::Postgres>, ms: u64| {
        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
        tx.commit().await.unwrap();
    };
    // Os dois já olharam e não acharam; quando a tabela abre, os dois gravam.
    let presa = segura().await;
    let ((), a, z) = tokio::join!(solta(presa, 700), toca(), toca());
    let mut st = [a.0, z.0];
    st.sort_unstable();
    assert_eq!(st, [S::CREATED, S::SERVICE_UNAVAILABLE], "{} {}", a.1, z.1);
    let (st, v) = toca().await;
    assert_eq!((st, &v["id"]), (S::OK, &corpo["id"]), "{v}");
    let outro = json!({ "modalidade": "US", "descricao": "Outro" });
    let presa = segura().await;
    let ((), (st, v)) = tokio::join!(solta(presa, 2600), b.pede(0, P, "POST", &r, Some(outro)));
    assert_eq!((st, &v["erro"]["codigo"]), (S::SERVICE_UNAVAILABLE, &json!("cheio")), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_numero_espera_alguem_dizer(dono: PgPool) {
    let b = banca(dono).await;
    let chave = pareia(&b, 0).await;
    let p0 = b.casas[0].paciente;
    let ficha = format!("/pacientes/{p0}/imagens");
    // Nome e nascimento iguais, e mesmo assim ninguém adivinha.
    let (st, v) = manda(&b, &chave, &ultrassom(&Exame::default(), CRU), "").await;
    assert_eq!((st, &v["casou"]), (S::CREATED, &json!(false)));
    assert_eq!(ve(&b, P, &ficha).await["estudos"].as_array().unwrap().len(), 0);
    let l = ve(&b, R, "/imagens/sem-dono").await;
    let e = &l["itens"][0];
    assert!(e["capa"].is_null(), "a recepção liga, mas não vê a imagem");
    let s = &e["sugestoes"][0];
    assert_eq!((&s["paciente"]["nome"], &s["certeza"]), (&json!("Nair Coelho"), &json!("alta")), "{e}");
    assert_eq!(s["porque"], json!(["O nome é o mesmo", "Nasceu no mesmo dia"]));
    let r = format!("/imagens/estudos/{}/ligar", t(&e["id"]));
    let (_, previa) = b.vai_e_volta(R, "POST", &r, json!({ "versao": 1, "paciente_id": p0 })).await;
    assert_eq!(previa["volta"][0], "O exame volta a esperar em Chegou sem dono.");

    // Liga, e depois descobre que era de outra pessoa. A recepção não troca: mexe no prontuário de duas pessoas.
    let versao: i32 = sqlx::query_scalar("select versao from estudos").fetch_one(&b.dono).await.unwrap();
    faz(&b, R, "POST", &r, json!({ "versao": versao, "paciente_id": p0 })).await;
    let outro = uuid::Uuid::now_v7();
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Raul Pimenta')")
        .bind(b.casas[0].id)
        .bind(outro)
        .execute(&b.dono)
        .await
        .unwrap();
    let troca = json!({ "versao": versao + 1, "paciente_id": outro, "motivo": "Era do Raul" });
    assert_eq!(erro(&b, 0, R, "POST", &r, troca.clone()).await.0, 403);
    assert_eq!(
        erro(&b, 0, P, "POST", &r, json!({ "versao": versao + 1, "paciente_id": outro })).await.1,
        "falta_texto"
    );
    let vizinho = json!({ "versao": versao + 1, "paciente_id": b.casas[1].paciente, "motivo": "Errei" });
    assert_eq!(erro(&b, 0, P, "POST", &r, vizinho).await.0, 404);
    let (_, previa) = b.vai_e_volta(P, "POST", &r, troca).await;
    assert_eq!(previa["volta"][0], "O exame volta para Nair Coelho.");
    let id = t(&e["id"]);
    for acao in ["soltar", "tirar"] {
        let versao: i32 = sqlx::query_scalar("select versao from estudos").fetch_one(&b.dono).await.unwrap();
        let c = json!({ "versao": versao, "motivo": "Imagem de teste" });
        b.vai_e_volta(P, "POST", &format!("/imagens/estudos/{id}/{acao}"), c).await;
    }
    // A segunda imagem do exame que alguém já ligou vai junto.
    let y = ultrassom(&Exame { instancia: "2.25.2002", ..Exame::default() }, CRU);
    assert_eq!(manda(&b, &chave, &y, "").await.1["casou"], true);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn arquivo_ruim_arquivo_cortado_e_arquivo_de_pasta(dono: PgPool) {
    let b = banca(dono).await;
    let chave = pareia(&b, 0).await;
    let x = ultrassom(&Exame::default(), CRU);
    let r = format!("/ponte/instancias/{}?origem=dicom&aparelho=US", hexa(b"outro"));
    let (st, v) = ponte(&b, "lumiar", &chave, "PUT", &r, x.clone()).await;
    assert_eq!(
        (st, &v["erro"]["codigo"]),
        (S::BAD_REQUEST, &json!("envio_errado")),
        "não é definitivo: a Ponte manda de novo"
    );
    for ruim in [b"<html>oi</html>".to_vec(), x[..900].to_vec(), vec![0; 4000]] {
        let (st, v) = manda(&b, &chave, &ruim, "").await;
        assert_eq!((st, &v["erro"]["codigo"]), (S::UNPROCESSABLE_ENTITY, &json!("arquivo_recusado")));
    }
    let resta: i64 =
        sqlx::query_scalar("select count(*) from estudo_instancias").fetch_one(&b.dono).await.unwrap();
    assert_eq!(resta, 0, "o que não serviu não ocupa espaço");
    assert_eq!(manda(&b, "slp_nada", &x, "").await.0, S::UNAUTHORIZED);

    // PDF do eletro numa subpasta com o nome da pessoa: nunca casa sozinho, mas o nome vira pista.
    let pdf = b"%PDF-1.4 exemplo".to_vec();
    let r = |n: &str, c: &[u8]| format!("/ponte/instancias/{}?origem=pasta&nome={n}&pasta=p1", hexa(c));
    let (st, v) =
        ponte(&b, "lumiar", &chave, "PUT", &r("Nair%20Coelho%2Fecg-01.pdf", &pdf), pdf.clone()).await;
    assert_eq!((st, &v["casou"]), (S::CREATED, &json!(false)), "{v}");
    let l = ve(&b, P, "/imagens/sem-dono").await;
    assert_eq!(l["itens"][0]["sugestoes"][0]["paciente"]["nome"], "Nair Coelho", "{l}");
    assert_eq!(l["itens"][0]["dito"]["nome"], "Nair Coelho");

    // O espaço conta no plano, e nunca barra exame.
    let usado: i64 = sqlx::query_scalar("select sum(tamanho)::bigint from estudo_instancias")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(usado, 16);
    // O que está guardado não se troca.
    assert!(sqlx::query("update estudo_instancias set tamanho = 1").execute(&b.dono).await.is_err());
    assert!(sqlx::query("delete from estudo_pedacos").execute(&b.dono).await.is_err());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn medir_dar_nome_e_ver_no_tempo(dono: PgPool) {
    let b = banca(dono).await;
    let chave = pareia(&b, 0).await;
    let p0 = b.casas[0].paciente;
    let mut feitos = vec![];
    for (n, dia) in ["20260810", "20261221"].into_iter().enumerate() {
        let (estudo, instancia) = (format!("2.25.{n}1"), format!("2.25.{n}2"));
        let x = ultrassom(
            &Exame { estudo: &estudo, instancia: &instancia, dia, quadros: 2, ..Exame::default() },
            CRU,
        );
        let i = t(&manda(&b, &chave, &x, "").await.1["id"]);
        let e = t(&ve(&b, P, "/imagens/sem-dono").await["itens"][0]["id"]);
        faz(&b, P, "POST", &format!("/imagens/estudos/{e}/ligar"), json!({ "versao": 1, "paciente_id": p0 }))
            .await;
        feitos.push((e, i));
    }
    let nova = |i: &str, x: i32, nome: &str| json!({ "instancia_id": i, "quadro": 1, "tipo": "distancia", "pontos": [[10, 10], [x, 10]], "nome": nome });
    let (e0, i0) = &feitos[0];
    let r0 = format!("/imagens/estudos/{e0}/marcas");
    let (m, _) = b.vai_e_volta(P, "POST", &r0, nova(i0, 30, "Vesícula")).await;
    // 20 pontos a 0,05 cm cada um.
    assert!((m["valor"].as_f64().unwrap() - 10.0).abs() < 1e-9, "{m}");
    let m = faz(&b, P, "POST", &r0, nova(i0, 30, "Vesícula")).await;
    let (e1, i1) = &feitos[1];
    faz(&b, P, "POST", &format!("/imagens/estudos/{e1}/marcas"), nova(i1, 34, "vesicula")).await;
    let l = ve(&b, P, &format!("/pacientes/{p0}/imagens/medidas")).await;
    assert_eq!(l["itens"].as_array().unwrap().len(), 1, "o acento não separa: {l}");
    let pontos = l["itens"][0]["pontos"].as_array().unwrap();
    assert_eq!((pontos[0]["valor"].as_f64(), pontos[1]["valor"].as_f64()), (Some(10.0), Some(12.0)));

    for (ruim, codigo) in [
        (json!({ "instancia_id": i0, "tipo": "distancia", "pontos": [[1, 1]] }), "medida_invalida"),
        (json!({ "instancia_id": i0, "tipo": "distancia", "pontos": [[1, 1], [900, 1]] }), "medida_invalida"),
        (
            json!({ "instancia_id": i0, "quadro": 2, "tipo": "distancia", "pontos": [[1, 1], [9, 1]] }),
            "medida_invalida",
        ),
        (json!({ "instancia_id": i0, "tipo": "nota", "pontos": [[1, 1]] }), "falta_texto"),
        (json!({ "instancia_id": i0, "tipo": "risco", "pontos": [[1, 1]] }), "medida_invalida"),
    ] {
        assert_eq!(erro(&b, 0, P, "POST", &r0, ruim).await, (422, codigo.into()));
    }
    let r = format!("/imagens/marcas/{}", t(&m["id"]));
    let v = faz(&b, P, "PATCH", &r, json!({ "versao": 1, "nome": "Vesícula biliar" })).await;
    assert_eq!((&v["nome"], &v["versao"]), (&json!("Vesícula biliar"), &json!(2)));
    b.vai_e_volta(P, "DELETE", &r, json!({ "versao": 2 })).await;
    // A medida é de quem fez.
    roda(&b, "update estudo_marcas set feita_por = (select u.id from usuarios u where u.clinica_id = estudo_marcas.clinica_id and u.id <> feita_por limit 1)").await;
    let agora: i32 = sqlx::query_scalar("select versao from estudo_marcas where id = $1::uuid")
        .bind(t(&m["id"]))
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(
        erro(&b, 0, P, "DELETE", &r, json!({ "versao": agora })).await,
        (409, "de_outra_pessoa".into())
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_um_no_seu_lugar(dono: PgPool) {
    let b = banca(dono).await;
    let chave = pareia(&b, 0).await;
    let p0 = b.casas[0].paciente;
    let i = t(&manda(&b, &chave, &ultrassom(&Exame::default(), CRU), "").await.1["id"]);
    let e = t(&ve(&b, P, "/imagens/sem-dono").await["itens"][0]["id"]);
    faz(&b, P, "POST", &format!("/imagens/estudos/{e}/ligar"), json!({ "versao": 1, "paciente_id": p0 }))
        .await;
    let mede = json!({ "instancia_id": i, "tipo": "distancia", "pontos": [[1, 1], [9, 1]] });
    let m = t(&faz(&b, P, "POST", &format!("/imagens/estudos/{e}/marcas"), mede.clone()).await["id"]);
    let ped = t(&pede(&b).await["id"]);
    let a = uuid::Uuid::now_v7();
    let ap = json!({ "id": a, "ae": "RX", "nome": "Raio-x", "ip": "192.168.0.31" });
    faz(&b, G, "POST", "/imagens/aparelhos", ap.clone()).await;
    let v = json!({ "versao": 1, "motivo": "Engano" });
    let pedido = json!({ "modalidade": "US", "descricao": "Abdome" });
    for (m, r, corpo, quem_nao) in [
        ("GET", format!("/pacientes/{p0}/imagens"), Value::Null, R),
        ("GET", format!("/pacientes/{p0}/imagens/medidas"), Value::Null, R),
        ("POST", format!("/pacientes/{p0}/imagens/pedidos"), pedido, E),
        ("POST", format!("/imagens/pedidos/{ped}/cancelar"), v.clone(), E),
        ("GET", format!("/imagens/estudos/{e}"), Value::Null, G),
        ("GET", format!("/imagens/instancias/{i}/arquivo"), Value::Null, R),
        ("POST", format!("/imagens/estudos/{e}/ligar"), json!({ "versao": 2, "paciente_id": p0 }), F),
        ("POST", format!("/imagens/estudos/{e}/soltar"), v.clone(), R),
        ("POST", format!("/imagens/estudos/{e}/tirar"), v.clone(), R),
        ("POST", format!("/imagens/estudos/{e}/marcas"), mede, E),
        ("PATCH", format!("/imagens/marcas/{m}"), json!({ "versao": 1, "nome": "A" }), E),
        ("DELETE", format!("/imagens/marcas/{m}"), v.clone(), E),
        ("PATCH", format!("/imagens/aparelhos/{a}"), json!({ "versao": 1, "nome": "Outro" }), P),
        ("DELETE", format!("/imagens/aparelhos/{a}"), v.clone(), P),
    ] {
        let corpo = (!corpo.is_null()).then_some(corpo);
        assert_eq!(b.pede(0, quem_nao, m, &r, corpo.clone()).await.0, S::FORBIDDEN, "{quem_nao:?} {m} {r}");
        let quem = if r.contains("aparelhos") { G } else { P };
        assert_eq!(b.pede(1, quem, m, &r, corpo).await.0, S::NOT_FOUND, "vizinho {m} {r}");
    }
    for (m, r, corpo) in [
        ("GET", "/imagens/sem-dono".to_owned(), Value::Null),
        ("GET", "/imagens/aparelhos".into(), Value::Null),
        ("POST", "/imagens/aparelhos".into(), ap),
        (
            "PATCH",
            "/imagens/ajustes".into(),
            json!({ "versao": 0, "ae": "SILVEA", "porta": 104, "guarda_dias": 30 }),
        ),
        (
            "PUT",
            format!("/imagens/pacs/{a}"),
            json!({ "nome": "Ar", "ae": "P", "endereco": "x", "porta": 1 }),
        ),
        ("PUT", format!("/imagens/pastas/{a}"), json!({ "caminho": "C:\\Exames" })),
        ("POST", "/imagens/pontes/codigo".into(), json!({ "pin": PIN })),
        ("POST", "/imagens/testar".into(), json!({ "tipo": "aparelho", "alvo_id": a })),
    ] {
        assert_eq!(b.pede(0, F, m, &r, (!corpo.is_null()).then_some(corpo)).await.0, S::FORBIDDEN, "{m} {r}");
    }
    assert_eq!(b.pede(1, P, "GET", "/imagens/sem-dono", None).await.1["total"], 0);
    // Desligou o módulo, ou a clínica é de psicologia: nem a tela nem a Ponte.
    b.atende(&["psicologia"]).await;
    assert_ne!(b.pede(0, P, "GET", &format!("/pacientes/{p0}/imagens"), None).await.0, S::OK);
    assert_ne!(ponte(&b, "lumiar", &chave, "GET", "/ponte/lista", vec![]).await.0, S::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_vizinha_nao_tira_nem_responde_pela_outra(dono: PgPool) {
    let b = banca(dono).await;
    let (k, d, a) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    let (pacs, pasta) = (format!("/imagens/pacs/{k}"), format!("/imagens/pastas/{d}"));
    let c = json!({ "nome": "Arquivo", "ae": "PACS", "endereco": "pacs.local", "porta": 104 });
    faz(&b, G, "PUT", &pacs, c.clone()).await;
    faz(&b, G, "PUT", &pasta, json!({ "caminho": "C:\\Exames" })).await;
    for r in [&pacs, &pasta] {
        assert_eq!(b.pede(1, G, "DELETE", r, None).await.0, S::NOT_FOUND, "{r}");
        for c in [P, R, E, F] {
            assert_eq!(b.pede(0, c, "DELETE", r, None).await.0, S::FORBIDDEN, "{c:?} {r}");
        }
    }
    // Guardar com o mesmo id também não alcança o da outra.
    b.pede(
        1,
        G,
        "PUT",
        &pacs,
        Some(json!({ "versao": 1, "nome": "Trocado", "ae": "X", "endereco": "x", "porta": 1 })),
    )
    .await;
    let l = ve(&b, G, "/imagens/aparelhos").await;
    assert_eq!((&l["pacs"][0]["nome"], l["pastas"].as_array().unwrap().len()), (&json!("Arquivo"), 1));

    // A Ponte de uma responde só o teste dela.
    let (nossa, dela) = (pareia(&b, 0).await, pareia(&b, 1).await);
    let ap = json!({ "id": a, "ae": "RX", "nome": "Raio-x", "ip": "192.168.0.31" });
    faz(&b, G, "POST", "/imagens/aparelhos", ap).await;
    let bate = || json!({ "versao": "1", "maquina": "X" }).to_string().into_bytes();
    ponte(&b, "lumiar", &nossa, "POST", "/ponte/batida", bate()).await;
    faz(&b, G, "POST", "/imagens/testar", json!({ "tipo": "aparelho", "alvo_id": a })).await;
    let abertos = async || {
        let (st, v) = ponte(&b, "lumiar", &nossa, "POST", "/ponte/batida", bate()).await;
        assert_eq!(st, S::OK, "{v}");
        v["pedidos"].as_array().unwrap().clone()
    };
    let r = format!("/ponte/pedidos/{}", t(&abertos().await[0]["id"]));
    let diz = |texto: &str| json!({ "certo": true, "texto": texto }).to_string().into_bytes();
    ponte(&b, "aroeira", &dela, "POST", &r, diz("Da outra")).await;
    assert_eq!(abertos().await.len(), 1, "o pedido continua esperando a Ponte certa");
    assert_eq!(ponte(&b, "lumiar", &dela, "POST", &r, diz("Da outra")).await.0, S::UNAUTHORIZED);
    assert_eq!(ponte(&b, "lumiar", "", "POST", &r, diz("De ninguém")).await.0, S::UNAUTHORIZED);
    assert_eq!(ponte(&b, "lumiar", &nossa, "POST", &r, diz("Respondeu.")).await.0, S::NO_CONTENT);
    assert_eq!(abertos().await.len(), 0);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_acao_tem_volta(dono: PgPool) {
    let b = banca(dono).await;
    let p0 = b.casas[0].paciente;
    let pedido = json!({ "modalidade": "DX", "descricao": "Tórax PA" });
    b.vai_e_volta(P, "POST", &format!("/pacientes/{p0}/imagens/pedidos"), pedido).await;
    let ped = t(&pede(&b).await["id"]);
    b.vai_e_volta(P, "POST", &format!("/imagens/pedidos/{ped}/cancelar"), json!({ "versao": 1 })).await;
    let (a, k, d) = (uuid::Uuid::now_v7(), uuid::Uuid::now_v7(), uuid::Uuid::now_v7());
    let ap = json!({ "id": a, "ae": "RX", "nome": "Raio-x", "ip": "192.168.0.31" });
    b.vai_e_volta(G, "POST", "/imagens/aparelhos", ap.clone()).await;
    faz(&b, G, "POST", "/imagens/aparelhos", ap).await;
    assert_eq!(
        erro(
            &b,
            0,
            G,
            "POST",
            "/imagens/aparelhos",
            json!({ "ae": "RX", "nome": "Outro", "ip": "192.168.0.32" })
        )
        .await
        .1,
        "ja_existe"
    );
    b.vai_e_volta(
        G,
        "PATCH",
        &format!("/imagens/aparelhos/{a}"),
        json!({ "versao": 1, "situacao": "recusado" }),
    )
    .await;
    b.vai_e_volta(G, "DELETE", &format!("/imagens/aparelhos/{a}"), json!({})).await;
    let pacs = json!({ "nome": "Arquivo", "ae": "PACS", "endereco": "pacs.local", "porta": 104 });
    b.vai_e_volta(G, "PUT", &format!("/imagens/pacs/{k}"), pacs.clone()).await;
    faz(&b, G, "PUT", &format!("/imagens/pacs/{k}"), pacs).await;
    b.vai_e_volta(G, "DELETE", &format!("/imagens/pacs/{k}"), json!({})).await;
    let pasta = json!({ "caminho": "C:\\Exames\\ECG", "modalidade": "ECG" });
    b.vai_e_volta(G, "PUT", &format!("/imagens/pastas/{d}"), pasta.clone()).await;
    faz(&b, G, "PUT", &format!("/imagens/pastas/{d}"), pasta).await;
    b.vai_e_volta(G, "DELETE", &format!("/imagens/pastas/{d}"), json!({})).await;
    b.vai_e_volta(
        G,
        "PATCH",
        "/imagens/ajustes",
        json!({ "versao": 0, "ae": "silvea2", "porta": 104, "guarda_dias": 60 }),
    )
    .await;
    assert_eq!(
        erro(
            &b,
            0,
            G,
            "PATCH",
            "/imagens/ajustes",
            json!({ "versao": 0, "ae": "S", "porta": 0, "guarda_dias": 1 })
        )
        .await
        .1,
        "porta_invalida"
    );
}

/// Clínica de duas profissões: o exame é de quem pediu. O que chegou sem pedido ninguém sabe de quem foi, e fica à vista.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_exame_e_da_profissao_de_quem_pediu(dono: PgPool) {
    let b = banca(dono).await;
    let chave = pareia(&b, 0).await;
    let p = b.casas[0].paciente;
    let ficha = format!("/pacientes/{p}/imagens");
    let (_, token) = b.duas_profissoes("medica", "odonto").await;
    let pedido = pede(&b).await;
    let acesso = t(&pedido["acesso"]);
    let ela = async |m: &str, r: String, corpo: Value| {
        b.pede_com("lumiar", Some(&token), m, &r, (m != "GET").then_some(corpo)).await
    };
    let quantos =
        |v: &Value| (v["pedidos"].as_array().unwrap().len(), v["estudos"].as_array().unwrap().len());
    assert_eq!(quantos(&ela("GET", ficha.clone(), json!({})).await.1), (0, 0));
    assert_eq!(quantos(&ve(&b, P, &ficha).await), (1, 0));
    let x = ultrassom(&Exame { acesso: &acesso, quadros: 3, ..Exame::default() }, CRU);
    let instancia = t(&manda(&b, &chave, &x, "").await.1["id"]);
    let estudo = t(&ve(&b, P, &ficha).await["estudos"][0]["id"]);
    assert_eq!(quantos(&ela("GET", ficha.clone(), json!({})).await.1), (0, 0));
    let marca =
        json!({ "instancia_id": instancia, "quadro": 1, "tipo": "distancia", "pontos": [[1, 1], [9, 1]] });
    let motivo = json!({ "versao": 1, "motivo": "Era de outra pessoa" });
    for (m, r, corpo) in [
        ("GET", format!("/imagens/estudos/{estudo}"), json!({})),
        ("GET", format!("/imagens/instancias/{instancia}/arquivo"), json!({})),
        ("POST", format!("/imagens/estudos/{estudo}/marcas"), marca),
        ("POST", format!("/imagens/estudos/{estudo}/ligar"), json!({ "versao": 1, "paciente_id": p })),
        ("POST", format!("/imagens/estudos/{estudo}/soltar"), motivo.clone()),
        ("POST", format!("/imagens/estudos/{estudo}/tirar"), motivo),
        ("POST", format!("/imagens/pedidos/{}/cancelar", t(&pedido["id"])), json!({ "versao": 1 })),
    ] {
        let (st, v) = ela(m, r.clone(), corpo).await;
        assert_eq!(
            (st, v["erro"]["codigo"].as_str()),
            (S::NOT_FOUND, Some("nao_encontrado")),
            "{m} {r}: {v}"
        );
    }
    roda(&b, "update estudos set pedido_id = null").await;
    assert_eq!(quantos(&ela("GET", ficha.clone(), json!({})).await.1), (0, 1));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ligar_a_outra_pessoa_mostra_a_diferenca_antes(dono: PgPool) {
    let b = banca(dono).await;
    let chave = pareia(&b, 0).await;
    let outro = uuid::Uuid::now_v7();
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Raul Pimenta')")
        .bind(b.casas[0].id)
        .bind(outro)
        .execute(&b.dono)
        .await
        .unwrap();
    manda(&b, &chave, &ultrassom(&Exame::default(), CRU), "").await;
    let e = t(&ve(&b, R, "/imagens/sem-dono").await["itens"][0]["id"]);
    let r = format!("/imagens/estudos/{e}/ligar");
    // O aparelho disse Nair, e a ficha é do Raul: nada se grava antes de alguém confirmar.
    let pedido = json!({ "versao": 1, "paciente_id": outro });
    assert_eq!(erro(&b, 0, R, "POST", &r, pedido).await, (409, "outra_pessoa".into()));
    let dela = "select paciente_id from estudos";
    let ligado: Option<uuid::Uuid> = sqlx::query_scalar(dela).fetch_one(&b.dono).await.unwrap();
    assert_eq!(ligado, None);
    faz(&b, R, "POST", &r, json!({ "versao": 1, "paciente_id": outro, "confere": true })).await;
    let ligado: Option<uuid::Uuid> = sqlx::query_scalar(dela).fetch_one(&b.dono).await.unwrap();
    assert_eq!(ligado, Some(outro));
}

/// A lista procura a pessoa de todos os exames de uma vez. O que vale para um não pode vazar para o do lado, e a pessoa
/// de cada um, a certeza e o porquê são os mesmos de quando ele está sozinho na lista.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_exame_da_lista_tem_as_suas_sugestoes(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::raw_sql(
        "create temp table c on commit drop as select c.id, (select id from salas s where s.clinica_id = c.id) as sala, \
             (select id from usuarios u where u.clinica_id = c.id limit 1) as quem, (select id from profissionais p where p.clinica_id = c.id) as prof, \
             (select id from pacientes p where p.clinica_id = c.id) as nair from clinicas c where slug = 'lumiar'; \
         insert into pacientes (clinica_id, id, nome, nascimento, cpf) select c.id, x.id::uuid, x.nome, x.dia::date, x.cpf from c, (values \
             ('00000000-0000-7000-8000-000000000001', 'Raul Pimenta', '1985-05-02', '52998224725'), \
             ('00000000-0000-7000-8000-000000000002', 'Ana Prado', '1990-01-01', null), ('00000000-0000-7000-8000-000000000003', 'Ana Brito', '1991-01-01', null), \
             ('00000000-0000-7000-8000-000000000004', 'Ana Veiga', '1992-01-01', null), ('00000000-0000-7000-8000-000000000005', 'Ana Monte', '1993-01-01', null), \
             ('00000000-0000-7000-8000-000000000006', 'Ana Falcão', '1994-01-01', null)) x(id, nome, dia, cpf); \
         insert into tipos_atendimento (clinica_id, id, nome, duracao_min) select id, id, 'Consulta', 30 from c; \
         insert into imagem_aparelhos (clinica_id, id, ae, nome, sala_id) select id, id, 'US_SALA1', 'Ultrassom', sala from c; \
         insert into compromissos (clinica_id, id, paciente_id, profissional_id, sala_id, tipo_id, inicio, fim, criado_por) \
             select id, id, nair, prof, sala, id, '2026-12-10 10:00-03', '2026-12-10 10:30-03', quem from c; \
         insert into imagem_pedidos (clinica_id, id, paciente_id, modalidade, descricao, comeca_em, acesso, estudo_uid, feita_por) \
             select id, id, '00000000-0000-7000-8000-000000000001', 'US', 'Abdome total', '2026-12-15 09:00-03', 'ABCD1234', '2.25.77', quem from c; \
         insert into estudos (clinica_id, id, uid, dele, dito, origem, modalidade, aparelho, feito_em, chegou_em, duvida) \
             select c.id, gen_random_uuid(), x.n::text, '', x.dito::jsonb, 'dicom', x.modalidade, x.aparelho, x.feito::timestamptz, now() - x.n * interval '1 minute', x.duvida \
             from c, (values \
             (1, '{\"nome\":\"NAIR COELHO\",\"nascimento\":\"1968-03-12\"}', 'US', 'US_SALA1', '2026-12-01 10:10-03', null), \
             (2, '{\"codigo\":\"529.982.247-25\"}', 'US', 'US_SALA1', '2026-12-01 10:10-03', null), \
             (3, '{\"nome\":\"RAUL PIMENTA\",\"codigo\":\" 00000000-0000-7000-8000-000000000001 \"}', 'US', null, '2026-12-01 10:10-03', 'Não bate.'), \
             (4, '{}', 'CT', 'US_SALA1', '2026-12-10 10:20-03', null), \
             (5, '{}', 'CT', 'RX', '2026-12-10 10:20-03', null), \
             (6, '{\"nome\":\"PEDRO LIMA\"}', 'US', 'US_SALA1', '2026-12-01 10:10-03', null), \
             (7, '{}', null, null, '2026-12-15 10:00-03', null), \
             (8, '{}', 'CT', null, '2026-12-15 10:00-03', null), \
             (9, '{\"nome\":\"NAIR SOUZA\",\"acesso\":\"ABCD1234\"}', 'US', null, '2026-12-15 10:00-03', null), \
             (10, '{\"nome\":\"ANA LIMA\",\"nascimento\":\"1992-01-01\"}', null, null, '2026-12-01 10:10-03', null), \
             (11, '{\"nome\":\"ANA PRADO BRITO VEIGA MONTE FALCAO\"}', null, null, '2026-12-01 10:10-03', null)) x(n, dito, modalidade, aparelho, feito, duvida)",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let nomes = |e: &Value| -> Vec<String> {
        let um = |s: &Value| {
            let porque: Vec<_> = s["porque"].as_array().unwrap().iter().map(t).collect();
            format!("{}, {}: {}", t(&s["paciente"]["nome"]), t(&s["certeza"]), porque.join(". "))
        };
        e["sugestoes"].as_array().unwrap().iter().map(um).collect()
    };
    let certo: [&[&str]; 11] = [
        &["Nair Coelho, alta: O nome é o mesmo. Nasceu no mesmo dia"],
        &["Raul Pimenta, media: O código é o desta ficha"],
        &["Raul Pimenta, media: O código é o desta ficha. O nome é o mesmo"],
        &["Nair Coelho, baixa: Estava nesta sala às 10:00"],
        &["Nair Coelho, baixa: Tinha horário às 10:00"],
        &[],
        &["Raul Pimenta, baixa: Espera este exame: Abdome total"],
        &[],
        &["Raul Pimenta, baixa: Espera este exame: Abdome total"],
        &["Ana Veiga, media: Parte do nome é igual. Nasceu no mesmo dia"],
        // Cinco empatam, e cabem quatro: ficam as fichas mais antigas, sempre na mesma ordem.
        &[
            "Ana Prado, media: O nome é o mesmo",
            "Ana Brito, media: O nome é o mesmo",
            "Ana Veiga, media: O nome é o mesmo",
            "Ana Monte, media: O nome é o mesmo",
        ],
    ];
    let juntos = ve(&b, R, "/imagens/sem-dono").await;
    let itens = juntos["itens"].as_array().unwrap();
    assert_eq!(itens.len(), certo.len());
    for (n, (e, certo)) in itens.iter().zip(certo).enumerate() {
        assert_eq!(nomes(e), certo, "exame {}", n + 1);
    }
    // Sozinho na lista, cada um diz o mesmo.
    for e in itens {
        sqlx::query("update estudos set tirado_em = case when id <> $1::uuid then now() end, tirado_por = case when id <> $1::uuid then (select id from usuarios u where u.clinica_id = estudos.clinica_id limit 1) end, \
             tirado_motivo = case when id <> $1::uuid then 'Teste' end")
            .bind(t(&e["id"]))
            .execute(&b.dono)
            .await
            .unwrap();
        let so = ve(&b, R, "/imagens/sem-dono").await;
        assert_eq!((&so["total"], &so["itens"][0]["sugestoes"]), (&json!(1), &e["sugestoes"]));
    }
}

/// A capa é a primeira imagem pelo número, e imagem sem número fica por último. As outras só contam.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_capa_e_a_primeira_imagem_e_as_outras_so_contam(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::raw_sql(
        "create temp table c on commit drop as select c.id, (select id from pacientes p where p.clinica_id = c.id) as nair from clinicas c where slug = 'lumiar'; \
         insert into estudos (clinica_id, id, uid, dele, origem, feito_em, paciente_id, casou) \
             select c.id, md5('e' || n)::uuid, n::text, '', 'dicom', now() - n * interval '1 day', nair, 'sozinho' from c, generate_series(1, 3) n; \
         insert into estudo_series (clinica_id, id, estudo_id, uid) select c.id, md5('e' || n)::uuid, md5('e' || n)::uuid, '1' from c, generate_series(1, 3) n; \
         insert into estudo_instancias (clinica_id, id, estudo_id, serie_id, numero, situacao, formato, tamanho, pedacos, sha256, quadros, dados) \
             select c.id, md5(x.i)::uuid, md5(x.e)::uuid, md5(x.e)::uuid, x.numero, x.situacao, 'dicom', 10, 1, sha256(x.i::bytea), x.quadros, x.dados::jsonb from c, (values \
             ('e1', 'sem', null, 'pronto', 1, '{\"mini\":\"sem\"}'), ('e1', 'dois', 2, 'pronto', 3, '{\"mini\":\"dois\"}'), ('e1', 'um', 1, 'pronto', 5, '{\"w\":8,\"mini\":\"um\"}'), \
             ('e1', 'zero', 0, 'subindo', 7, '{\"mini\":\"zero\"}'), \
             ('e2', 'partes', 1, 'pronto', 2, '{\"w\":8,\"partes\":[[[1,2]],[[3,4]]]}')) x(e, i, numero, situacao, quadros, dados)",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    let v = ve(&b, P, &format!("/pacientes/{}/imagens", b.casas[0].paciente)).await;
    let l: Vec<_> = v["estudos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| json!([e["imagens"], e["quadros"], e["capa"]["quadros"], e["capa"]["dados"]]))
        .collect();
    assert_eq!(
        json!(l),
        json!([
            [3, 9, 5, { "mini": "um" }],
            [1, 2, 2, { "w": 8, "partes": [[[1, 2]]] }],
            [0, 0, null, null]
        ])
    );
    assert_eq!(v["estudos"][2]["capa"], Value::Null, "sem imagem pronta não há capa");
}
