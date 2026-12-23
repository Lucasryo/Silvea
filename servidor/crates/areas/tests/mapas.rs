//! A boca e a garganta, a deglutição e a casa por cômodos.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;

async fn envelhece(b: &apoio::Banca, tabela: &str) {
    let sql = format!(
        "alter table {tabela} disable trigger user; update {tabela} set criada_em = now() - interval '3 days'; \
         alter table {tabela} enable trigger user"
    );
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(&b.dono).await.unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_risco_da_casa_fica_aberto_ate_alguem_resolver(dono: PgPool) {
    let b = banca(dono).await;
    let r = format!("/pacientes/{}/mapas/casa", b.casas[0].paciente);
    let novo = json!({ "lugar": "banheiro", "tipo": "sem_apoio", "grau": 3, "combinado": " Barra ao lado do vaso " });
    b.vai_e_volta(Profissional, "POST", &r, novo.clone()).await;
    for (campo, valor) in [("lugar", json!("lingua_dorso")), ("tipo", json!("forca")), ("grau", json!(4))] {
        let mut v = novo.clone();
        v[campo] = valor;
        recusa(&b, "POST", &r, v, (422, "achado_invalido")).await;
    }
    recusa(&b, "POST", &r, json!({ "lugar": "sala", "tipo": "outro" }), (422, "falta_nota")).await;
    let outro = format!("/pacientes/{}/mapas/telhado", b.casas[0].paciente);
    recusa(&b, "POST", &outro, novo.clone(), (404, "nao_encontrado")).await;

    let mut com_id = novo.clone();
    com_id["id"] = json!(novo_id());
    let a = certo(&b, "POST", &r, com_id.clone()).await;
    assert_eq!((&a["combinado"], &a["situacao"]), (&json!("Barra ao lado do vaso"), &json!("aberto")));
    assert_eq!(quem_atende(&b, "POST", &r, com_id).await.0, S::OK, "o mesmo envio não grava dois");
    recusa(&b, "POST", &r, novo.clone(), (409, "ja_aberto")).await;

    let um = format!("/mapas/casa/{}", id(&a));
    recusa(
        &b,
        "PATCH",
        &format!("/mapas/garganta/{}", id(&a)),
        json!({ "versao": 1 }),
        (404, "nao_encontrado"),
    )
    .await;
    b.vai_e_volta(Profissional, "PATCH", &um, json!({ "versao": 1, "grau": null, "nota": "Box de vidro" }))
        .await;
    envelhece(&b, "mapa_achados").await;
    let versao = async || conta(&b, "select versao::bigint from mapa_achados").await;
    recusa(&b, "PATCH", &um, json!({ "versao": versao().await, "grau": 1 }), (409, "passou_um_dia")).await;
    // O que se combinou e o que se resolveu valem em qualquer visita.
    certo(&b, "PATCH", &um, json!({ "versao": versao().await, "combinado": "Barra e tapete" })).await;
    let v = json!({ "versao": versao().await, "situacao": "resolvido" });
    b.vai_e_volta(Profissional, "PATCH", &um, v).await;
    let v = certo(&b, "PATCH", &um, json!({ "versao": versao().await, "situacao": "resolvido" })).await;
    assert!(v["resolvido_em"].is_string() && v["pode_mudar"] == json!(false), "{v}");
    recusa(&b, "PATCH", &um, json!({ "versao": 1, "situacao": "aberto" }), (409, "versao_antiga")).await;
    certo(&b, "POST", &r, novo).await;
    let l = certo(&b, "GET", &r, json!({})).await;
    let situacoes: Vec<&Value> = l["itens"].as_array().unwrap().iter().map(|x| &x["situacao"]).collect();
    assert_eq!(situacoes, ["aberto", "resolvido"]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_prova_de_degluticao_nao_muda_e_a_nova_vem_na_frente(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let r = format!("/pacientes/{p}/degluticoes");
    let nova = json!({ "nivel": 0, "libera": "nao", "sinais": ["tosse", "voz_molhada", "tosse"], "parou_em": "epiglote", "manobra": "Queixo para baixo" });
    b.vai_e_volta(Profissional, "POST", &r, nova.clone()).await;
    for (campo, valor) in [
        ("nivel", json!(8)),
        ("libera", json!("talvez")),
        ("sinais", json!(["febre"])),
        ("parou_em", json!("banheiro")),
    ] {
        let mut v = nova.clone();
        v[campo] = valor;
        recusa(&b, "POST", &r, v, (422, "prova_invalida")).await;
    }
    let mut com_id = nova;
    com_id["id"] = json!(novo_id());
    let a = certo(&b, "POST", &r, com_id.clone()).await;
    assert_eq!(a["sinais"], json!(["tosse", "voz_molhada"]));
    assert_eq!(quem_atende(&b, "POST", &r, com_id).await.0, S::OK);
    certo(&b, "POST", &r, json!({ "nivel": 2, "libera": "cuidado" })).await;
    let l = certo(&b, "GET", &format!("/pacientes/{p}/mapas/garganta"), json!({})).await;
    let niveis: Vec<&Value> = l["provas"].as_array().unwrap().iter().map(|x| &x["nivel"]).collect();
    assert_eq!(niveis, [2, 0]);
}

/// Atendimento encerrado fecha o que nasceu nele, e o de outra pessoa não serve.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn segue_o_atendimento(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let a = atendimento(&b, p).await;
    let boca = format!("/pacientes/{p}/mapas/garganta");
    let achado = json!({ "lugar": "lingua_base", "tipo": "forca", "grau": 2, "atendimento_id": a });
    let x = certo(&b, "POST", &boca, achado.clone()).await;
    let prova = json!({ "nivel": 4, "libera": "sim", "atendimento_id": a });
    certo(&b, "POST", &format!("/pacientes/{p}/degluticoes"), prova.clone()).await;
    let outra = format!("/pacientes/{}/degluticoes", outra_pessoa(&b).await);
    let r = quem_atende(&b, "POST", &outra, prova.clone()).await;
    assert!(r.0.is_client_error(), "{}", r.1);
    encerra(&b, a).await;
    let um = format!("/mapas/garganta/{}", id(&x));
    recusa(&b, "PATCH", &um, json!({ "versao": 1, "grau": 1 }), (409, "ja_encerrado")).await;
    certo(&b, "PATCH", &um, json!({ "versao": 1, "situacao": "resolvido" })).await;
    recusa(&b, "POST", &format!("/pacientes/{p}/degluticoes"), prova, (409, "ja_encerrado")).await;
}

/// Cada desenho é de uma profissão: a outra não abre, mesmo com o módulo ligado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn um_desenho_nao_aparece_na_outra_profissao(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    for (area, abre, fecha) in [("fono", "garganta", "casa"), ("terapia_ocupacional", "casa", "garganta")] {
        b.atende(&[area]).await;
        certo(&b, "GET", &format!("/pacientes/{p}/mapas/{abre}"), json!({})).await;
        recusa(&b, "GET", &format!("/pacientes/{p}/mapas/{fecha}"), json!({}), (403, "modulo_desligado"))
            .await;
    }
}
