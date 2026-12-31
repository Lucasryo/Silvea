use apoio::Banca;
use axum::http::{StatusCode as S, header};
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{E, F, G, P, R, banca, codigo, erro};

/// Um PDF que não é múltiplo do pedaço, para a última parte ser menor.
fn pdf(tamanho: usize) -> Vec<u8> {
    let mut v = b"%PDF-1.7\n".to_vec();
    v.extend((0..tamanho - 9).map(|i| u8::try_from(i % 251).unwrap()));
    v
}
async fn envia(b: &Banca, c: Cargo, paciente: Uuid, q: &str, corpo: Vec<u8>) -> (S, Value) {
    let (st, _, r) =
        b.pede_arquivo(0, c, "POST", &format!("/pacientes/{paciente}/anexos/enviar?{q}"), corpo).await;
    (st, serde_json::from_slice(&r).unwrap())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn arquivo_vai_e_volta_igual(dono: PgPool) {
    let b = banca(dono).await;
    let nair = b.casas[0].paciente;
    let bytes = pdf(1_300_000);
    let id = Uuid::now_v7();
    let q = format!("id={id}&tipo=laudo&titulo=Raio%20X%20%22m%C3%A3o%22&feito_em=2026-12-01");
    let (st, a) = envia(&b, P, nair, &q, bytes.clone()).await;
    assert_eq!(
        (st, &a["formato"], &a["tamanho"], &a["situacao"]),
        (S::CREATED, &json!("pdf"), &json!(1_300_000), &json!("pronto")),
        "{a}"
    );
    // A resposta se perdeu e a tela mandou de novo: o mesmo arquivo, uma vez só.
    assert_eq!(envia(&b, P, nair, &q, bytes.clone()).await.1["id"], a["id"]);
    let (n, resumo): (i64, Vec<u8>) =
        sqlx::query_as("select (select count(*) from anexo_pedacos), sha256 from anexos")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(n, 3);
    assert_eq!(resumo, sha2_de(&b, &bytes).await);

    let rota = format!("/anexos/{id}/arquivo");
    let (st, h, volta) = b.pede_arquivo(0, P, "GET", &rota, vec![]).await;
    assert!(st == S::OK && volta == bytes);
    let c = |n: header::HeaderName| h[n].to_str().unwrap().to_owned();
    assert_eq!(
        (c(header::CONTENT_TYPE).as_str(), c(header::CONTENT_LENGTH).as_str()),
        ("application/pdf", "1300000")
    );
    assert!(
        c(header::CONTENT_DISPOSITION).starts_with("attachment;")
            && c(header::CONTENT_SECURITY_POLICY).contains("sandbox")
    );
    let leu: i64 = sqlx::query_scalar(
        "select count(distinct (usuario_id, alvo_id)) from auditoria where acao = 'leu_prontuario' or acao like 'leu%'",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(leu, 1, "abrir laudo é ler o prontuário");

    // Ninguém troca o que foi enviado, nem quem tem acesso direto ao banco pelo papel do servidor.
    for sql in [
        "update anexos set sha256 = sha256(''), tamanho = 1",
        "update anexo_pedacos set bytes = 'x'",
        "delete from anexo_pedacos",
        "insert into anexo_pedacos (clinica_id, anexo_id, n, bytes) select clinica_id, id, 9, 'x' from anexos",
    ] {
        assert!(sqlx::raw_sql(sql).execute(&b.dono).await.is_err(), "{sql}");
    }
}
async fn sha2_de(b: &Banca, bytes: &[u8]) -> Vec<u8> {
    sqlx::query_scalar("select sha256($1)").bind(bytes).fetch_one(&b.dono).await.unwrap()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_ve_quem_envia_e_quem_exclui(dono: PgPool) {
    let b = banca(dono).await;
    let nair = b.casas[0].paciente;
    // A recepção recebe o exame no balcão e envia, mas não abre depois.
    let (st, exame) = envia(&b, R, nair, "tipo=exame&titulo=Hemograma", pdf(100)).await;
    assert_eq!(st, S::CREATED);
    let (st, doc) = envia(&b, R, nair, "tipo=documento&titulo=Carteirinha", pdf(100)).await;
    assert_eq!(st, S::CREATED);
    let (e, d) = (exame["id"].as_str().unwrap(), doc["id"].as_str().unwrap());
    let lista = async |c| {
        b.pede(0, c, "GET", &format!("/pacientes/{nair}/anexos"), None).await.1["itens"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(
        [lista(R).await, lista(G).await, lista(F).await, lista(P).await, lista(E).await],
        [1, 1, 1, 2, 2]
    );
    for (c, ve) in [(R, S::NOT_FOUND), (G, S::NOT_FOUND), (F, S::NOT_FOUND), (P, S::OK), (E, S::OK)] {
        assert_eq!(b.pede_arquivo(0, c, "GET", &format!("/anexos/{e}/arquivo"), vec![]).await.0, ve);
        assert_eq!(b.pede_arquivo(0, c, "GET", &format!("/anexos/{d}/arquivo"), vec![]).await.0, S::OK);
    }
    assert_eq!(envia(&b, F, nair, "tipo=documento&titulo=x", pdf(100)).await.0, S::FORBIDDEN);
    assert_eq!(envia(&b, F, nair, "tipo=exame&titulo=x", pdf(100)).await.0, S::FORBIDDEN);

    let ex = format!("/anexos/{e}/excluir");
    let c = |v: i32, m: &str| Some(json!({ "versao": v, "motivo": m }));
    // Quem enviou errado tira na hora, mesmo sem poder abrir. Passados 15 minutos, não mais. Outra pessoa, nunca.
    let (st, x) = envia(&b, R, nair, "tipo=exame&titulo=Trocado", pdf(100)).await;
    assert_eq!(st, S::CREATED);
    let tira = |acao: &str| format!("/anexos/{}/{acao}", x["id"].as_str().unwrap());
    assert_eq!(erro(&b, G, "POST", &tira("excluir"), c(1, "paciente errado")).await.0, S::NOT_FOUND);
    assert_eq!(erro(&b, R, "POST", &tira("excluir"), c(1, "")).await.1, "falta_motivo");
    assert_eq!(b.pede(0, R, "POST", &tira("excluir"), c(1, "paciente errado")).await.0, S::OK);
    assert_eq!(b.pede(0, R, "POST", &tira("voltar"), Some(json!({ "versao": 2 }))).await.0, S::OK);
    assert_eq!(b.pede(0, R, "POST", &tira("excluir"), c(3, "paciente errado")).await.0, S::OK);
    let novo = json!({ "versao": 4, "titulo": "Outro" });
    assert_eq!(
        b.pede(0, R, "PATCH", &format!("/anexos/{}", x["id"].as_str().unwrap()), Some(novo)).await.0,
        S::NOT_FOUND
    );
    let anotou: (i64, Uuid) = sqlx::query_as(
        "select count(*) over (), usuario_id from auditoria where acao = 'excluiu_arquivo' and detalhe->>'motivo' = 'paciente errado' limit 1",
    )
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!(anotou, (2, b.casas[0].pessoas[&R].id));
    sqlx::raw_sql(
        "alter table anexos disable trigger anexo_enviado; update anexos set enviado_em = now() - interval '16 minutes'; \
         alter table anexos enable trigger anexo_enviado",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    assert_eq!(erro(&b, R, "POST", &ex, c(1, "paciente errado")).await.0, S::NOT_FOUND, "passou da hora");
    assert_eq!(erro(&b, E, "POST", &ex, c(1, "paciente errado")).await.0, S::FORBIDDEN);
    assert_eq!(erro(&b, P, "POST", &ex, c(1, "x")).await.1, "falta_motivo");
    assert_eq!(erro(&b, P, "POST", &ex, c(9, "paciente errado")).await.1, "versao_antiga");
    assert_eq!(b.pede(0, P, "POST", &ex, c(1, "paciente errado")).await.0, S::OK);
    assert_eq!(b.pede_arquivo(0, P, "GET", &format!("/anexos/{e}/arquivo"), vec![]).await.0, S::NOT_FOUND);
    assert_eq!(lista(P).await, 1);
    let l = b.pede(0, P, "GET", &format!("/pacientes/{nair}/anexos?excluidos=true"), None).await.1;
    assert_eq!(l["itens"][2]["excluido_motivo"], "paciente errado", "{l}");
    assert_eq!(
        b.pede(0, P, "POST", &format!("/anexos/{e}/voltar"), Some(json!({ "versao": 2 }))).await.0,
        S::OK
    );
    assert_eq!(
        b.pede_arquivo(0, P, "GET", &format!("/anexos/{e}/arquivo"), vec![]).await.0,
        S::OK,
        "voltou inteiro"
    );
    // Tirar do prontuário abriria o exame para a recepção: só quem escreve nele.
    assert_eq!(
        b.pede(0, E, "PATCH", &format!("/anexos/{e}"), Some(json!({ "versao": 3, "tipo": "documento" })))
            .await
            .0,
        S::FORBIDDEN
    );
    assert_eq!(
        b.pede(0, R, "PATCH", &format!("/anexos/{d}"), Some(json!({ "versao": 1, "tipo": "exame" }))).await.0,
        S::FORBIDDEN
    );
    let (st, v) = b
        .pede(
            0,
            R,
            "PATCH",
            &format!("/anexos/{d}"),
            Some(json!({ "versao": 1, "titulo": "Carteirinha nova" })),
        )
        .await;
    assert_eq!((st, &v["titulo"], &v["versao"]), (S::OK, &json!("Carteirinha nova"), &json!(2)));

    // A casa ao lado.
    assert_eq!(b.pede(1, P, "GET", &format!("/pacientes/{nair}/anexos"), None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede_arquivo(1, P, "GET", &format!("/anexos/{e}/arquivo"), vec![]).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "POST", &ex, c(3, "paciente errado")).await.0, S::NOT_FOUND);
    assert_eq!(
        b.pede(1, P, "PATCH", &format!("/anexos/{e}"), Some(json!({ "versao": 3, "titulo": "x" }))).await.0,
        S::NOT_FOUND
    );
    assert_eq!(
        b.pede(1, P, "POST", &format!("/anexos/{e}/voltar"), Some(json!({ "versao": 3 }))).await.0,
        S::NOT_FOUND
    );
    assert_eq!(
        b.pede_arquivo(
            1,
            P,
            "POST",
            &format!("/pacientes/{nair}/anexos/enviar?tipo=exame&titulo=x"),
            pdf(100)
        )
        .await
        .0,
        S::NOT_FOUND
    );
    let h: String =
        sqlx::query_scalar("select string_agg(detalhe::text, ' ') from auditoria where acao like '%arquivo'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert!(!h.contains("Hemograma") && !h.contains("Carteirinha"), "{h}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn arquivo_que_nao_serve(dono: PgPool) {
    let b = banca(dono).await;
    let nair = b.casas[0].paciente;
    for (q, corpo, cod) in [
        ("tipo=exame&titulo=foto.pdf", b"<html><script>alert(1)</script>".to_vec(), "arquivo_nao_serve"),
        ("tipo=exame&titulo=x", vec![], "arquivo_nao_serve"),
        ("tipo=exame&titulo=x", pdf((15 << 20) + 1), "arquivo_grande"),
        ("tipo=exame&titulo=%20", pdf(100), "falta_titulo"),
        ("tipo=video&titulo=x", pdf(100), "tipo_desconhecido"),
    ] {
        let (st, r) = envia(&b, P, nair, q, corpo).await;
        assert_eq!((st, codigo(&r)), (S::UNPROCESSABLE_ENTITY, cod));
    }
    assert_eq!(envia(&b, P, nair, "tipo=foto&titulo=x", pdf(15 << 20)).await.0, S::CREATED, "o limite cabe");
    // O grande demais ficou pela metade e não aparece. O próximo envio, uma hora depois, varre.
    assert_eq!(
        b.pede(0, P, "GET", &format!("/pacientes/{nair}/anexos"), None).await.1["itens"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    sqlx::query("update anexos set enviado_em = now() - interval '2 hours' where situacao = 'subindo'")
        .execute(&b.dono)
        .await
        .unwrap();
    envia(&b, P, nair, "tipo=foto&titulo=y", pdf(100)).await;
    let n: i64 = sqlx::query_scalar("select count(*) from anexos").fetch_one(&b.dono).await.unwrap();
    assert_eq!(n, 2);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn exames_no_tempo(dono: PgPool) {
    let b = banca(dono).await;
    let nair = b.casas[0].paciente;
    let rota = format!("/pacientes/{nair}/exames");
    let (_, laudo) = envia(&b, P, nair, "tipo=laudo&titulo=Hemograma", pdf(100)).await;
    let exame = |dia: &str, v: Value, anexo: &Value| {
        json!({ "nome": "Glicemia", "feito_em": dia, "laboratorio": "Lab Exemplo", "anexo_id": anexo, "itens": [
            { "nome": "Glicose", "valor": v, "unidade": "mg/dL", "faixa_min": 70, "faixa_max": "99,5" },
            { "nome": "Observação", "texto": "Amostra em jejum" }] })
    };
    let (st, a) = b.pede(0, P, "POST", &rota, Some(exame("2026-06-01", json!("99,5"), &laudo["id"]))).await;
    assert_eq!(
        (st, &a["itens"][0]["fora"], &a["itens"][0]["valor"], &a["itens"][1]["fora"]),
        (S::CREATED, &json!("dentro"), &json!(99.5), &Value::Null),
        "{a}"
    );
    let (_, z) = b.pede(0, P, "POST", &rota, Some(exame("2026-12-01", json!(112.3), &Value::Null))).await;
    assert_eq!(z["itens"][0]["fora"], "acima");
    b.pede(0, P, "POST", &rota, Some(exame("2026-09-01", json!(60), &Value::Null))).await;
    let t = b.pede(0, E, "GET", &format!("{rota}/no-tempo"), None).await.1;
    let g = t["itens"].as_array().unwrap().iter().find(|i| i["nome"] == "Glicose").unwrap();
    let v: Vec<(&Value, &Value)> =
        g["pontos"].as_array().unwrap().iter().map(|p| (&p["valor"], &p["fora"])).collect();
    assert_eq!(json!(v), json!([[99.5, "dentro"], [60, "abaixo"], [112.3, "acima"]]));

    // Errou: retira com motivo, some da linha e continua na lista. E volta.
    let r = format!("/exames/{}/retirar", z["id"].as_str().unwrap());
    assert_eq!(
        b.pede(0, P, "POST", &r, Some(json!({ "versao": 1, "motivo": "exame de outra pessoa" }))).await.0,
        S::OK
    );
    let conta = async || {
        b.pede(0, P, "GET", &format!("{rota}/no-tempo"), None).await.1["itens"][0]["pontos"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(conta().await, 2);
    assert_eq!(b.pede(0, P, "GET", &rota, None).await.1["itens"].as_array().unwrap().len(), 3);
    assert_eq!(
        erro(&b, P, "POST", &r, Some(json!({ "versao": 1, "motivo": "de novo" }))).await.1,
        "versao_antiga"
    );
    assert_eq!(
        b.pede(0, P, "POST", &r.replace("retirar", "voltar"), Some(json!({ "versao": 2 }))).await.0,
        S::OK
    );
    assert_eq!(conta().await, 3);
    assert!(sqlx::raw_sql("update exame_itens set valor = 1").execute(&b.dono).await.is_err());
    assert!(sqlx::raw_sql("update exames set nome = 'xx'").execute(&b.dono).await.is_err());

    for (campo, v, cod) in [
        ("feito_em", json!("2999-01-01"), "data_invalida"),
        ("itens", json!([]), "falta_resultado"),
        ("itens", json!([{ "nome": "x" }]), "falta_resultado"),
        ("itens", json!([{ "nome": "x", "valor": "alto" }]), "numero_invalido"),
        ("itens", json!([{ "nome": "x", "valor": 1, "faixa_min": 9, "faixa_max": 1 }]), "faixa_invalida"),
        ("nome", json!(" "), "falta_nome"),
    ] {
        let mut e = exame("2026-06-01", json!(1), &Value::Null);
        e[campo] = v;
        assert_eq!(erro(&b, P, "POST", &rota, Some(e)).await, (S::UNPROCESSABLE_ENTITY, cod.into()));
    }
    for c in [R, F, G] {
        assert_eq!(b.pede(0, c, "GET", &rota, None).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, c, "GET", &format!("{rota}/no-tempo"), None).await.0, S::FORBIDDEN);
    }
    for c in [R, E, F, G] {
        assert_eq!(
            b.pede(0, c, "POST", &rota, Some(exame("2026-06-01", json!(1), &Value::Null))).await.0,
            S::FORBIDDEN
        );
        assert_eq!(
            b.pede(0, c, "POST", &r, Some(json!({ "versao": 3, "motivo": "teste de acesso" }))).await.0,
            S::FORBIDDEN
        );
    }
    // A casa ao lado, inteira, e o arquivo de um paciente no exame de outro.
    assert_eq!(b.pede(1, P, "GET", &rota, None).await.0, S::NOT_FOUND);
    assert_eq!(b.pede(1, P, "GET", &format!("{rota}/no-tempo"), None).await.0, S::NOT_FOUND);
    assert_eq!(
        b.pede(1, P, "POST", &rota, Some(exame("2026-06-01", json!(1), &Value::Null))).await.0,
        S::NOT_FOUND
    );
    assert_eq!(
        b.pede(1, P, "POST", &r, Some(json!({ "versao": 3, "motivo": "teste de acesso" }))).await.0,
        S::NOT_FOUND
    );
    let dela = format!("/pacientes/{}/exames", b.casas[1].paciente);
    assert_eq!(
        b.pede(1, P, "POST", &dela, Some(exame("2026-06-01", json!(1), &laudo["id"]))).await.0,
        S::NOT_FOUND
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn fotos_em_serie(dono: PgPool) {
    let b = banca(dono).await;
    let nair = b.casas[0].paciente;
    let jpeg = || [vec![0xFF, 0xD8, 0xFF, 0xE0], vec![7; 200]].concat();
    let rota = format!("/pacientes/{nair}/fotos/series");
    b.atende(&["estetica"]).await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'fotos_comparadas', 'ligado' from clinicas")
        .execute(&b.dono)
        .await
        .unwrap();
    let q = "tipo=foto&titulo=Antes&feito_em=2026-10-01&serie=Rosto%20%20de%20frente";
    let (st, antes) = envia(&b, P, nair, q, jpeg()).await;
    assert_eq!((st, &antes["serie"]), (S::CREATED, &json!("Rosto de frente")), "{antes}");
    let (_, depois) = envia(&b, P, nair, "tipo=foto&titulo=Depois&feito_em=2026-12-01", jpeg()).await;
    assert_eq!(depois["serie"], Value::Null);
    let (st, r) = envia(&b, P, nair, "tipo=exame&titulo=x&serie=Rosto", jpeg()).await;
    assert_eq!((st, codigo(&r)), (S::UNPROCESSABLE_ENTITY, "serie_so_de_foto"));
    let outro = format!("tipo=foto&titulo=x&atendimento_id={}", Uuid::now_v7());
    assert_eq!(envia(&b, P, nair, &outro, jpeg()).await.0, S::NOT_FOUND);

    let r = format!("/anexos/{}", depois["id"].as_str().unwrap());
    let muda = |v: i32, serie: Value| Some(json!({ "versao": v, "serie": serie }));
    assert_eq!(erro(&b, P, "PATCH", &r, muda(1, json!("x"))).await.1, "serie_invalida");
    let (st, d) = b.pede(0, P, "PATCH", &r, muda(1, json!("rosto de FRENTE"))).await;
    assert_eq!(st, S::OK, "{d}");
    let (st, l) = b.pede(0, P, "GET", &rota, None).await;
    assert_eq!(st, S::OK, "{l}");
    assert_eq!(l["itens"].as_array().unwrap().len(), 1, "é a mesma série: {l}");
    let fotos = &l["itens"][0]["fotos"];
    assert_eq!(
        (&fotos[0]["anexo_id"], &fotos[1]["anexo_id"]),
        (&antes["id"], &depois["id"]),
        "da mais antiga"
    );
    assert_eq!(fotos[0]["feito_em"], json!("2026-10-01"));

    // Só mudar o título não tira da série; virar exame tira.
    let (_, d) = b.pede(0, P, "PATCH", &r, Some(json!({ "versao": 2, "titulo": "Dois meses" }))).await;
    assert_eq!(d["serie"], json!("rosto de FRENTE"));
    let (_, d) = b.pede(0, P, "PATCH", &r, Some(json!({ "versao": 3, "tipo": "exame" }))).await;
    assert_eq!(d["serie"], Value::Null, "{d}");
    let r = format!("/anexos/{}", antes["id"].as_str().unwrap());
    assert_eq!(b.pede(0, P, "PATCH", &r, muda(1, Value::Null)).await.1["serie"], Value::Null);
    assert_eq!(b.pede(0, P, "GET", &rota, None).await.1["itens"], json!([]));

    assert_eq!(b.pede(0, R, "GET", &rota, None).await.0, S::FORBIDDEN);
    assert_eq!(b.pede(1, P, "GET", &rota, None).await.0, S::NOT_FOUND, "vizinho");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_o_modulo_nao_ha_serie(dono: PgPool) {
    let b = banca(dono).await;
    let nair = b.casas[0].paciente;
    let foto = [vec![0xFF, 0xD8, 0xFF, 0xE0], vec![7; 200]].concat();
    let (st, r) = envia(&b, P, nair, "tipo=foto&titulo=x&serie=Rosto", foto.clone()).await;
    assert_eq!((st, codigo(&r)), (S::FORBIDDEN, "modulo_desligado"));
    let (st, a) = envia(&b, P, nair, "tipo=foto&titulo=x", foto).await;
    assert_eq!(st, S::CREATED, "a foto comum continua: {a}");
    let r = format!("/anexos/{}", a["id"].as_str().unwrap());
    let muda = Some(json!({ "versao": 1, "serie": "Rosto" }));
    assert_eq!(erro(&b, P, "PATCH", &r, muda).await.1, "modulo_desligado");
    assert_eq!(b.pede(0, P, "GET", &format!("/pacientes/{nair}/fotos/series"), None).await.0, S::FORBIDDEN);
}

/// Clínica de duas profissões: exame, laudo e foto são de quem atende numa delas. Papel de balcão, o que a enfermagem ou a
/// recepção enviou e o que veio de outro sistema são de todas.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn arquivo_e_exame_de_cada_profissao(dono: PgPool) {
    let b = banca(dono).await;
    let nair = b.casas[0].paciente;
    let (_, token) = b.duas_profissoes("medica", "odonto").await;
    let manda = async |c: Cargo, q: &str| {
        let (st, v) = envia(&b, c, nair, q, pdf(100)).await;
        assert_eq!(st, S::CREATED, "{v}");
        v["id"].as_str().unwrap().to_owned()
    };
    let laudo = manda(P, "tipo=laudo&titulo=Hemograma").await;
    let rg = manda(R, "tipo=documento&titulo=Identidade").await;
    let da_enfermagem = manda(E, "tipo=exame&titulo=Glicemia").await;
    let importado = manda(P, "tipo=exame&titulo=De%20antes").await;
    sqlx::query(
        "with m as (insert into importacoes (clinica_id, id, tipo, arquivo, colunas, total, criada_por) \
             select clinica_id, gen_random_uuid(), 'arquivos', 'fotos.zip', '[]', 1, enviado_por from anexos where id = $1::uuid returning *) \
         insert into importacao_linhas (clinica_id, importacao_id, n, situacao, alvo_id) select clinica_id, id, 1, 'entrou', $1::uuid from m",
    )
    .bind(&importado)
    .execute(&b.dono)
    .await
    .unwrap();
    let exames = format!("/pacientes/{nair}/exames");
    let exame = json!({ "nome": "Glicemia", "feito_em": "2026-06-01", "itens": [{ "nome": "Glicose", "valor": 90, "unidade": "mg/dL" }] });
    let (st, x) = b.pede(0, P, "POST", &exames, Some(exame.clone())).await;
    assert_eq!(st, S::CREATED, "{x}");

    let ela = async |m: &str, r: String, corpo: Value| {
        b.pede_com("lumiar", Some(&token), m, &r, (m != "GET").then_some(corpo)).await
    };
    let anexos = format!("/pacientes/{nair}/anexos");
    let (_, l) = ela("GET", anexos.clone(), json!({})).await;
    let mut vistos: Vec<&str> =
        l["itens"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    vistos.sort_unstable();
    let mut certo = vec![rg.as_str(), &da_enfermagem, &importado];
    certo.sort_unstable();
    assert_eq!(vistos, certo);
    assert_eq!(ela("GET", exames.clone(), json!({})).await.1["itens"], json!([]));
    assert_eq!(ela("GET", format!("{exames}/no-tempo"), json!({})).await.1["itens"], json!([]));
    let motivo = json!({ "versao": 1, "motivo": "Era de outra pessoa" });
    let mut com_laudo = exame;
    com_laudo["anexo_id"] = json!(laudo);
    for (m, r, corpo) in [
        ("GET", format!("/anexos/{laudo}/arquivo"), json!({})),
        ("PATCH", format!("/anexos/{laudo}"), json!({ "versao": 1, "titulo": "Outro" })),
        ("POST", format!("/anexos/{laudo}/excluir"), motivo.clone()),
        ("POST", format!("/exames/{}/retirar", x["id"].as_str().unwrap()), motivo),
        ("POST", exames.clone(), com_laudo),
    ] {
        let (st, v) = ela(m, r.clone(), corpo).await;
        assert_eq!((st, codigo(&v)), (S::NOT_FOUND, "nao_encontrado"), "{m} {r}: {v}");
    }
    // O arquivo da pessoa, pedido por ela, leva só o que ela lê, e diz isso.
    let (st, v) = ela("POST", format!("/pacientes/{nair}/levar"), json!({ "pin": apoio::PIN })).await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(v["dados"]["anexos"].as_array().unwrap().len(), 3);
    assert!(v["dados"]["exames"].is_null() && v["aviso_da_profissao"].is_string(), "{v}");
    assert!(!v["aviso"].as_str().unwrap().contains("Tudo que a clínica guarda"), "{v}");

    // Quem fez vê tudo o que é seu, e quem só lê vê as duas.
    for c in [P, E] {
        let (_, l) = b.pede(0, c, "GET", &anexos, None).await;
        assert_eq!(l["itens"].as_array().unwrap().len(), 4, "{c:?}");
        let (_, l) = b.pede(0, c, "GET", &exames, None).await;
        assert_eq!(l["itens"].as_array().unwrap().len(), 1, "{c:?}");
    }
}
