//! A alergia escrita em qualquer texto da pessoa conta ao receitar: consulta passada, complemento, histórico de outro
//! sistema e documento. Uma pergunta, respondida uma vez.
#![allow(clippy::unwrap_used)]
mod comum;

use apoio::{Banca, PIN};
use axum::http::StatusCode;
use comum::*;
use nucleo::novo_id;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const NAO: (u16, &str) = (409, "alergia_no_texto");

async fn receita(b: &Banca) -> Value {
    let e = json!({ "paciente_id": b.casas[0].paciente, "itens": [{ "medicamento_id": med(2), "dose": 1, "vezes": 3, "dias": 5, "quantidade": 15 }] });
    let (st, r) = medica(b, "POST", "/receitas", e).await;
    assert_eq!(st, 201, "{r}");
    r
}
async fn assina(b: &Banca, r: &Value) -> (StatusCode, Value) {
    let rota = format!("/receitas/{}/assinar", r["id"].as_str().unwrap());
    medica(b, "POST", &rota, json!({ "versao": r["versao"], "pin": PIN })).await
}
fn recado(r: &(StatusCode, Value)) -> &str {
    r.1["erro"]["mensagem"].as_str().unwrap_or_default()
}
/// O atendimento aberto desta pessoa: o que o texto trazido deixou aberto serve igual.
async fn atende(b: &Banca) -> String {
    let c = json!({ "paciente_id": b.casas[0].paciente });
    let (st, a) = medica(b, "POST", "/atendimentos", c).await;
    assert!(st.is_success(), "{a}");
    a["id"].as_str().unwrap().to_owned()
}

/// Uma consulta encerrada com este texto.
async fn passada(b: &Banca, texto: &str) -> String {
    let id = atende(b).await;
    let rota = format!("/atendimentos/{id}");
    let r = medica(b, "PUT", &format!("{rota}/rascunho"), json!({ "versao": 1, "texto": texto })).await;
    assert_eq!(r.0, 200, "{}", r.1);
    let r = medica(b, "POST", &format!("{rota}/encerrar"), json!({ "versao": 2, "pin": PIN })).await;
    assert_eq!(r.0, 200, "{}", r.1);
    id
}
async fn trazido(b: &Banca, casa: usize, tipo: &str, titulo: Option<&str>, texto: &str) -> Uuid {
    let (c, m, id) = (&b.casas[casa], novo_id(), novo_id());
    sqlx::query("insert into importacoes (clinica_id, id, tipo, arquivo, colunas, total, criada_por) values ($1, $2, 'evolucoes', 'a.csv', '[]', 1, $2)")
        .bind(c.id).bind(m).execute(&b.dono).await.unwrap();
    sqlx::query("insert into trazidos (clinica_id, id, paciente_id, tipo, quando, quando_texto, titulo, texto, fonte, marca, importacao_id, linha) \
         values ($1, $2, $3, $4, '2019-03-12 12:00+00', '12/03/2019', $5, $6, 'outro', $2, $7, 1)")
        .bind(c.id).bind(id).bind(c.paciente).bind(tipo).bind(titulo).bind(texto).bind(m).execute(&b.dono).await.unwrap();
    id
}
async fn ficha(b: &Banca) -> Value {
    let (st, v) = medica(b, "GET", &format!("/pacientes/{}/alergias", b.casas[0].paciente), json!({})).await;
    assert_eq!(st, 200, "{v}");
    v
}
fn nomes(v: &Value) -> Vec<&str> {
    v["escritas"].as_array().unwrap().iter().map(|x| x["substancia"].as_str().unwrap()).collect()
}
/// "Não é dela", das frases que a tela mostrou.
async fn nao_e(b: &Banca, x: &Value) -> StatusCode {
    let frases: Vec<&Value> = x["vezes"].as_array().unwrap().iter().map(|v| &v["id"]).collect();
    let rota = format!("/pacientes/{}/alergias-de-outro", b.casas[0].paciente);
    medica(b, "POST", &rota, json!({ "substancia": x["substancia"], "frases": frases })).await.0
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_alergia_da_consulta_passada_segura_a_receita(dono: PgPool) {
    let b = banca(dono).await;
    passada(&b, "Dor lombar.\nRefere alergia a dipirona. Repouso.").await;
    passada(&b, "Retorno. Nega alergias. Melhor da dor.").await;
    let v = ficha(&b).await;
    assert_eq!(nomes(&v), ["Dipirona"], "negação mais nova não apaga sozinha: {v}");
    assert_eq!(v["escritas"][0]["vezes"][0]["frase"], "Refere alergia a dipirona", "{v}");
    assert_eq!(v["escritas"][0]["vezes"][0]["de"], "consulta");

    let r = receita(&b).await;
    let e = assina(&b, &r).await;
    assert_eq!(codigo(&e), NAO);
    assert!(recado(&e).contains("está escrito: \"Refere alergia a dipirona\""), "{}", recado(&e));
    let rota = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    assert_eq!(medica(&b, "POST", &rota, json!({ "substancia": "Dipirona" })).await.0, 201);
    assert_eq!(assina(&b, &r).await.0, 200);
    assert_eq!(ficha(&b).await["escritas"], json!([]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_historico_trazido_conta_inteiro(dono: PgPool) {
    let b = banca(dono).await;
    trazido(
        &b,
        0,
        "evolucao",
        None,
        "Consulta de rotina.\nHAS em uso de losartana.\nPA 130x80\nALERGIAS: DIPIRONA",
    )
    .await;
    trazido(&b, 0, "anotacao", Some("Alergias no sistema antigo"), "penicilina e AAS").await;
    let v = ficha(&b).await;
    let mut l = nomes(&v);
    l.sort_unstable();
    assert_eq!(l, ["AAS", "DIPIRONA", "Penicilina"], "{v}");
    assert!(v["escritas"].as_array().unwrap().iter().all(|x| x["vezes"][0]["em"] == "2019-03-12"), "{v}");
    let r = receita(&b).await;
    assert_eq!(codigo(&assina(&b, &r).await), NAO);
}

/// O complemento e o documento também são texto da pessoa, e a receita de dentro de outra consulta confere os dois.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn complemento_e_documento_contam(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let id = passada(&b, "Dor lombar. Repouso.").await;
    let r = medica(
        &b,
        "POST",
        &format!("/atendimentos/{id}/adendos"),
        json!({ "texto": "A paciente ligou: a novalgina deu bolinha no corpo todo.", "pin": PIN }),
    )
    .await;
    assert_eq!(r.0, 201, "{}", r.1);
    assert_eq!(nomes(&ficha(&b).await), ["Novalgina"]);
    sqlx::query("insert into documentos (clinica_id, id, paciente_id, profissional_id, tipo, assina, titulo, base, texto, criado_por) \
         values ($1, $2, $3, $4, 'encaminhamento', 'profissional', 'Encaminhamento', 'x', 'Encaminho à cardiologia. Alérgica a penicilina.', $5)")
        .bind(c.id).bind(novo_id()).bind(c.paciente).bind(c.profissional).bind(novo_id()).execute(&b.dono).await.unwrap();
    let v = ficha(&b).await;
    assert_eq!(nomes(&v).len(), 2, "{v}");
    let agora = atende(&b).await;
    let e = json!({ "paciente_id": c.paciente, "atendimento_id": agora, "itens": [{ "medicamento_id": med(2), "dose": 1, "vezes": 3, "dias": 5, "quantidade": 15 }] });
    let (_, r) = medica(&b, "POST", "/receitas", e).await;
    assert_eq!(codigo(&assina(&b, &r).await), NAO);
    // Cancelado não é mais papel de ninguém.
    sqlx::query("delete from documentos").execute(&b.dono).await.unwrap();
    assert_eq!(nomes(&ficha(&b).await), ["Novalgina"]);
}

/// A folha de infusão é a prescrição de dentro da clínica: confere o mesmo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_infusao_confere_o_passado(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'infusao', 'ligado' from clinicas")
        .execute(&b.dono).await.unwrap();
    passada(&b, "Alérgica a dipirona.").await;
    let i = json!({ "id": Uuid::from_u128(9), "medicamento": "Paracetamol", "dose": "1 g", "diluente": "Soro 0,9%", "volume_ml": 100, "minutos": 30, "via": "ev" });
    let (st, f) =
        medica(&b, "POST", "/infusoes", json!({ "paciente_id": b.casas[0].paciente, "itens": [i] })).await;
    assert_eq!(st, 201, "{f}");
    let rota = format!("/infusoes/{}/assinar", f["id"].as_str().unwrap());
    let e = medica(&b, "POST", &rota, json!({ "versao": 1, "pin": PIN })).await;
    assert_eq!(codigo(&e), NAO, "{}", e.1);
    assert_eq!(nao_e(&b, &ficha(&b).await["escritas"][0]).await, 204);
    assert_eq!(medica(&b, "POST", &rota, json!({ "versao": 1, "pin": PIN })).await.0, 200);
}

/// A resposta fica com quem e quando, e vale para a frase lida. Frase nova, pergunta nova.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_resposta_do_passado_nao_se_repete(dono: PgPool) {
    let b = banca(dono).await;
    passada(&b, "Mãe alérgica a penicilina. Pai teve anafilaxia a dipirona.").await;
    assert_eq!(ficha(&b).await["escritas"], json!([]), "alergia de parente não conta");
    passada(&b, "Filho com alergia a dipirona.").await;
    passada(&b, "Filho com alergia a dipirona. Dor de cabeça.").await;
    passada(&b, "Alérgica a dipirona, segundo o filho.").await;
    let v = ficha(&b).await;
    assert_eq!(nomes(&v), ["Dipirona"], "uma pergunta só: {v}");
    assert_eq!(v["escritas"][0]["vezes"].as_array().unwrap().len(), 2, "cada frase aparece uma vez: {v}");
    for _ in 0..2 {
        assert_eq!(nao_e(&b, &v["escritas"][0]).await, 204);
    }
    assert_eq!(
        conta(
            &b,
            "select count(*) from alergias_de_outro where usuario_id is not null and quando is not null"
        )
        .await,
        2
    );
    assert_eq!(conta(&b, "select count(*) from auditoria where acao = 'disse_de_outro'").await, 1);
    assert_eq!(ficha(&b).await["escritas"], json!([]));
    let r = receita(&b).await;
    assert_eq!(assina(&b, &r).await.0, 200);

    // A mesma frase, escrita depois da resposta, é de outra conversa: pergunta.
    passada(&b, "Filho com alergia a dipirona.").await;
    let v = ficha(&b).await;
    assert_eq!(nomes(&v), ["Dipirona"]);
    assert_eq!(nao_e(&b, &v["escritas"][0]).await, 204);
    assert_eq!(ficha(&b).await["escritas"], json!([]));
    // E a retirada da ficha, com motivo, também é resposta para o que já estava escrito.
    passada(&b, "Alergia a penicilina.").await;
    let rota = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    let (_, a) = medica(&b, "POST", &rota, json!({ "substancia": "Penicilina" })).await;
    let retira = format!("{rota}/{}/retirar", a["id"].as_str().unwrap());
    assert_eq!(medica(&b, "POST", &retira, json!({ "motivo": "Era do irmão" })).await.0, 204);
    assert_eq!(ficha(&b).await["escritas"], json!([]));
}

/// A vizinha não conta aqui nem responde por ninguém daqui.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_texto_da_vizinha_nao_conta(dono: PgPool) {
    let b = banca(dono).await;
    trazido(&b, 1, "evolucao", None, "Alérgica a dipirona").await;
    assert_eq!(ficha(&b).await["escritas"], json!([]));
    passada(&b, "Alérgica a penicilina.").await;
    let v = ficha(&b).await;
    let p = b.casas[0].paciente;
    let e = json!({ "substancia": "Penicilina", "frases": [v["escritas"][0]["vezes"][0]["id"]] });
    let rota = format!("/pacientes/{p}/alergias-de-outro");
    assert_eq!(b.pede(1, Profissional, "POST", &rota, Some(e.clone())).await.0, 404);
    assert_eq!(b.pede(1, Profissional, "GET", &format!("/pacientes/{p}/alergias"), None).await.0, 404);
    assert_eq!(b.pede(0, Recepcao, "POST", &rota, Some(e)).await.0, 403);
    assert_eq!(b.pede(0, Recepcao, "GET", &format!("/pacientes/{p}/alergias"), None).await.0, 403);
    assert_eq!(ficha(&b).await, v);
}

/// Alergia é de todos, e o texto é de quem escreveu: da outra profissão sai só o nome do remédio conhecido.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn da_outra_profissao_sai_o_nome_e_nunca_o_texto(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let (_, token) = b.duas_profissoes("medica", "psicologia").await;
    let ela = async |m: &str, r: &str, c: Value| b.pede_com("lumiar", Some(&token), m, r, Some(c)).await;
    let (st, a) = ela("POST", "/atendimentos", json!({ "paciente_id": p })).await;
    assert_eq!(st, 201, "{a}");
    let rota = format!("/atendimentos/{}/rascunho", a["id"].as_str().unwrap());
    let segredo = "Contou do divórcio e de uma alergia a dipirona. Tem alergia a visita do padrasto.";
    assert_eq!(ela("PUT", &rota, json!({ "versao": 1, "texto": segredo })).await.0, 200);
    let v = ficha(&b).await;
    assert_eq!(nomes(&v), ["Dipirona"], "{v}");
    let t = v.to_string().to_lowercase();
    assert!(!t.contains("divórcio") && !t.contains("padrasto") && !t.contains("visita"), "{v}");
    let x = &v["escritas"][0]["vezes"][0];
    assert_eq!((&x["frase"], &x["em"], &x["de"]), (&Value::Null, &Value::Null, &json!("outra")));
    let r = receita(&b).await;
    let e = assina(&b, &r).await;
    assert_eq!(codigo(&e), NAO);
    assert!(!recado(&e).contains("divórcio"), "{}", recado(&e));
    assert_eq!(nao_e(&b, &v["escritas"][0]).await, 204);
    assert_eq!(assina(&b, &r).await.0, 200);
}

/// "Ninguém perguntou" só quando é verdade: a negação escrita aparece com o dia, e a alergia escrita vem antes dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_negacao_escrita_aparece_com_o_dia(dono: PgPool) {
    let b = banca(dono).await;
    passada(&b, "Dor de garganta.").await;
    assert_eq!(ficha(&b).await["negada_no_texto"], Value::Null);
    trazido(&b, 0, "evolucao", None, "Retorno. Nega alergias.").await;
    assert_eq!(ficha(&b).await["negada_no_texto"]["em"], "2019-03-12");
    let id = atende(&b).await;
    let (_, a) = medica(&b, "GET", &format!("/atendimentos/{id}"), json!({})).await;
    assert_eq!(
        (&a["alergias_escritas"], &a["alergia_negada_no_texto"]["em"]),
        (&json!([]), &json!("2019-03-12")),
        "{a}"
    );
    passada(&b, "Alérgica a dipirona.").await;
    let v = ficha(&b).await;
    assert_eq!((nomes(&v), &v["negada_no_texto"]), (vec!["Dipirona"], &Value::Null));
}

/// O texto da consulta de agora é com `/relido`: na ficha dela, não pergunta duas vezes.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_consulta_de_agora_nao_pergunta_duas_vezes(dono: PgPool) {
    let b = banca(dono).await;
    let id = atende(&b).await;
    let rota = format!("/atendimentos/{id}");
    let texto = json!({ "versao": 1, "texto": "Filho com alergia a dipirona." });
    assert_eq!(medica(&b, "PUT", &format!("{rota}/rascunho"), texto).await.0, 200);
    assert_eq!(medica(&b, "GET", &rota, json!({})).await.1["alergias_escritas"], json!([]));
    let v = ficha(&b).await;
    assert_eq!(nomes(&v), ["Dipirona"], "fora dela, conta");
    let so_dela = format!("/pacientes/{}/alergias?consulta={id}", b.casas[0].paciente);
    assert_eq!(medica(&b, "GET", &so_dela, json!({})).await.1["escritas"], json!([]));
    // Respondida de fora, a consulta também sabe.
    assert_eq!(nao_e(&b, &v["escritas"][0]).await, 204);
    let (_, r) = medica(&b, "GET", &format!("{rota}/relido"), json!({})).await;
    assert_eq!((&r["alergias"], &r["respondidas"]), (&json!([]), &json!(["dipirona"])), "{r}");
}

/// Ficha de mil consultas: a primeira leitura lê tudo, e as seguintes só o que mudou.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn mil_consultas_nao_seguram_a_tela(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let texto = "Paciente retorna para acompanhamento. Refere melhora da dor lombar com o uso da medicação. \
        Nega febre, falta de ar e perda de peso. PA 130x80, FC 72. Ausculta limpa, abdome flácido e sem dor. \
        Mantenho losartana 50 mg de manhã e sinvastatina 20 mg à noite. Solicito hemograma, glicemia e perfil lipídico. \
        Oriento caminhada, menos sal e retorno em três meses com os exames. ".repeat(3);
    sqlx::query("insert into atendimentos (clinica_id, id, paciente_id, profissional_id, situacao, texto, encerrado_em, encerrado_por, resumo_hash, comecou_em) \
         select $1, gen_random_uuid(), $2, $3, 'encerrado', $4 || n || case n when 700 then ' Alérgica a dipirona.' else '' end, now(), $3, 'x', \
             now() - n * interval '3 days' from generate_series(1, 1000) n")
        .bind(c.id).bind(c.paciente).bind(c.profissional).bind(texto).execute(&b.dono).await.unwrap();
    let mede = async || {
        let t = std::time::Instant::now();
        assert_eq!(nomes(&ficha(&b).await), ["Dipirona"]);
        t.elapsed()
    };
    // A melhor de três: máquina cheia atrasa uma, não as três.
    let (primeira, segunda) = (mede().await, mede().await.min(mede().await).min(mede().await));
    assert!(segunda * 4 < primeira, "{primeira:?} e depois {segunda:?}");
}

/// O que a planilha trouxe e não virou campo é uma linha por coluna, e o nome da coluna faz parte do que se diz.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_bloco_de_outro_sistema_se_le_linha_a_linha(dono: PgPool) {
    let b = banca(dono).await;
    let t = "Profissão: professora\nDoença prévia: asma\nEmpolou com: dipirona\nDados de saúde, Alergia a penicilina: S\n\
        Dados de saúde, Alergia a AAS: N\nAlergia a látex: N\nChoque c/: contraste\nSulfa?: sim";
    trazido(&b, 0, "cadastro", Some("Trouxe do outro sistema"), t).await;
    let v = ficha(&b).await;
    let mut l = nomes(&v);
    l.sort_unstable();
    assert_eq!(l, ["Contraste", "Dipirona", "Penicilina", "Sulfa"], "{v}");
    assert_eq!(v["escritas"][0]["vezes"][0]["de"], "historico");
    let r = receita(&b).await;
    assert_eq!(codigo(&assina(&b, &r).await), NAO);
    for x in v["escritas"].as_array().unwrap() {
        assert_eq!(nao_e(&b, x).await, 204);
    }
    assert_eq!(ficha(&b).await["escritas"], json!([]));
    assert_eq!(assina(&b, &r).await.0, 200);
}

/// Renovar é outra receita com os mesmos itens: a alergia escrita segura do mesmo jeito. E o remédio que o texto manda e
/// que ficou fora da receita por causa da alergia não vira pergunta: vira a linha que conta a troca.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_renovacao_tambem_para_e_o_trocado_vira_linha(dono: PgPool) {
    let b = banca(dono).await;
    passada(&b, "Empolou toda com amoxicilina.").await;
    let renovada = receita(&b).await;
    assert_eq!(codigo(&assina(&b, &renovada).await), NAO, "renovação não passa por fora");
    let rota = format!("/pacientes/{}/alergias", b.casas[0].paciente);
    assert_eq!(medica(&b, "POST", &rota, json!({ "substancia": "Amoxicilina" })).await.0, 201);
    assert_eq!(assina(&b, &renovada).await.0, 200);

    let id = atende(&b).await;
    let texto = "Infecção de garganta. Vou receitar amoxicilina 500 mg de 8/8h, troquei por azitromicina.";
    let r =
        medica(&b, "PUT", &format!("/atendimentos/{id}/rascunho"), json!({ "versao": 1, "texto": texto }))
            .await;
    assert_eq!(r.0, StatusCode::OK, "{}", r.1);
    let (st, v) = medica(&b, "GET", &format!("/atendimentos/{id}/relido"), json!({})).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let nomes = |l: &Value| {
        l.as_array().unwrap().iter().map(|x| x["nome"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(nomes(&v["trocados"]), ["Amoxicilina"], "{v}");
    assert!(!nomes(&v["citados"]).contains(&"Amoxicilina".to_owned()), "a pergunta some: {v}");
    assert_eq!(v["trocados"][0]["linha"], "Amoxicilina não foi prescrito por causa da alergia.");
}
