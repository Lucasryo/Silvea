//! A anotação sigilosa: só quem escreveu abre, e o texto e o tamanho dele não aparecem em lugar nenhum.
#![allow(clippy::unwrap_used, clippy::panic)]
mod comum;
use comum::*;
use serde_json::{Value, json};
use sqlx::PgPool;

const SEGREDO: &str = "Contou do irmão e pediu que ninguém soubesse";

/// Cada linha de cada tabela do banco como texto. É onde o segredo não pode estar.
async fn banco_inteiro(b: &apoio::Banca) -> Vec<(String, String)> {
    let tabelas: Vec<String> = sqlx::query_scalar(
        "select format('%I.%I', schemaname, tablename) from pg_tables where schemaname not in ('pg_catalog', 'information_schema')",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    let mut sai = vec![];
    for t in tabelas {
        let sql = format!("select coalesce(string_agg(to_jsonb(t)::text, E'\\n'), '') from {t} t");
        let v: String = sqlx::query_scalar(sqlx::AssertSqlSafe(sql)).fetch_one(&b.dono).await.unwrap();
        sai.push((t, v));
    }
    sai
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_quem_escreveu_abre(dono: PgPool) {
    let b = banca(dono).await;
    let p = b.casas[0].paciente;
    let rota = format!("/pacientes/{p}/sigilosas");
    let feita = certo(&b, "POST", &rota, json!({ "texto": SEGREDO })).await;
    assert!(feita.get("texto").is_none(), "quem grava não recebe o texto de volta");
    let dela = format!("/sigilosas/{}", id(&feita));
    assert_eq!(certo(&b, "GET", &dela, json!({})).await["texto"], SEGREDO);

    let (_, token) = colega(&b).await;
    let gerencia = b.casas[0].pessoas[&Gerencia].token.clone();
    let enfermagem = b.casas[0].pessoas[&Enfermagem].token.clone();
    for (quem, t) in [("colega", &token), ("gerência", &gerencia), ("enfermagem", &enfermagem)] {
        let (st, l) = b.pede_com("lumiar", Some(t), "GET", &rota, None).await;
        if st == S::OK {
            assert_eq!(
                (l["itens"].as_array().unwrap().len(), &l["itens"][0]["minha"]),
                (1, &json!(false)),
                "{quem}: {l}"
            );
            assert!(!l.to_string().contains("irmão") && l["itens"][0].get("texto").is_none(), "{quem}: {l}");
        } else {
            assert_eq!(st, S::FORBIDDEN, "{quem}");
        }
        for (metodo, corpo) in [
            ("GET", None),
            ("PUT", Some(json!({ "versao": 1, "texto": "Troquei" }))),
            ("DELETE", Some(json!({ "versao": 1 }))),
        ] {
            let r = b.pede_com("lumiar", Some(t), metodo, &dela, corpo).await;
            assert_eq!(r.0, S::FORBIDDEN, "{quem} {metodo}: {}", r.1);
            assert!(!r.1.to_string().contains("irmão"));
        }
    }
    // Quem tem prontuário e não escreveu lê o porquê.
    let r = b.pede_com("lumiar", Some(&token), "GET", &dela, None).await;
    assert_eq!(codigo(&r), (403, "so_o_autor"), "{}", r.1);
    // Repetir o id de outra pessoa não conta que ele existe.
    let r = b
        .pede_com("lumiar", Some(&token), "POST", &rota, Some(json!({ "id": id(&feita), "texto": "Oi" })))
        .await;
    assert_eq!(r.0, S::NOT_FOUND);
    assert_eq!(certo(&b, "GET", &dela, json!({})).await["texto"], SEGREDO);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn no_banco_inteiro_so_ha_cifra_e_sempre_do_mesmo_tamanho(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/sigilosas", b.casas[0].paciente);
    // Escrever, mudar, apagar, voltar e recusar: tudo o que deixa rastro.
    let curta = id(&certo(&b, "POST", &rota, json!({ "texto": "irmão" })).await);
    let longa = id(&certo(&b, "POST", &rota, json!({ "texto": format!("{SEGREDO}. ").repeat(80) })).await);
    let dela = format!("/sigilosas/{curta}");
    certo(&b, "PUT", &dela, json!({ "versao": 1, "texto": SEGREDO })).await;
    let (st, r) = b.volta(0, Profissional, b.passo(0).await, "desfazer").await;
    assert_eq!(st, S::OK, "{r}");
    assert!(!r.to_string().contains("irmão"));
    assert_eq!(certo(&b, "GET", &dela, json!({})).await["texto"], "irmão", "a volta traz o texto de antes");
    certo(&b, "DELETE", &format!("/sigilosas/{longa}"), json!({ "versao": 1 })).await;
    let (st, previa) =
        quem_atende(&b, "GET", &format!("/passos/{}/desfazer", b.passo(0).await), json!({})).await;
    assert_eq!(st, S::OK);
    assert!(!previa.to_string().contains("irmão") && !previa.to_string().contains("cifra"), "{previa}");
    recusa(&b, "PUT", &dela, json!({ "versao": 1, "texto": SEGREDO }), (409, "versao_antiga")).await;
    let demais = format!("irmão {}", "a".repeat(17_000));
    let r = quem_atende(&b, "POST", &rota, json!({ "texto": demais })).await;
    assert_eq!(codigo(&r), (422, "texto_longo"));
    assert!(!r.1.to_string().contains("irmão"));
    recusa(&b, "POST", &rota, json!({ "texto": "  " }), (422, "vazia")).await;

    let tudo = banco_inteiro(&b).await;
    assert!(tudo.iter().any(|(t, _)| t == "public.passo_linhas"), "o diário entra na conta");
    for (t, v) in &tudo {
        assert!(!v.contains("irmão") && !v.contains("ninguém soubesse"), "o texto está em {t}");
    }
    let tamanhos: Vec<i32> =
        sqlx::query_scalar("select distinct length(cifra) from sigilosas").fetch_all(&b.dono).await.unwrap();
    assert_eq!(tamanhos, [21_892]);
    // No diário, cada cifra guardada também tem o tamanho cheio.
    let (_, diario) = tudo.iter().find(|(t, _)| t == "public.passo_linhas").unwrap();
    let cifras: Vec<usize> = diario.split('"').filter(|p| p.len() > 1000).map(str::len).collect();
    assert!(!cifras.is_empty() && cifras.iter().all(|n| *n == 21_892), "{cifras:?}");
    // O histórico que a gerência lê tem o id e mais nada.
    let detalhes: Vec<Value> = sqlx::query_scalar(
        "select detalhe from auditoria where acao like '%sigilosa' and detalhe is not null",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert!(detalhes.len() >= 4);
    for d in detalhes {
        assert_eq!(d.as_object().unwrap().keys().collect::<Vec<_>>(), ["id"], "{d}");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_banco_recusa_texto_claro_e_troca_de_dono(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/sigilosas", b.casas[0].paciente);
    certo(&b, "POST", &rota, json!({ "texto": SEGREDO })).await;
    for sql in [
        "update sigilosas set cifra = 'Contou do irmão'",
        "update sigilosas set cifra = left(cifra, 400)",
        "update sigilosas set cifra = repeat('a', 21892)",
    ] {
        let e = pelo_sql(&b, sql).await;
        assert!(e.contains("sigilosa_fechada"), "{sql}: {e}");
    }
    let e =
        pelo_sql(&b, "update sigilosas set autor_id = (select id from usuarios where cargo = 'Gerencia')")
            .await;
    assert!(e.contains("de quem escreveu"), "{e}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn volta_atras_so_pela_mao_de_quem_escreveu(dono: PgPool) {
    let b = banca(dono).await;
    let rota = format!("/pacientes/{}/sigilosas", b.casas[0].paciente);
    vai_e_volta(&b, "POST", &rota, json!({ "texto": SEGREDO })).await;
    let feita = id(&certo(&b, "POST", &rota, json!({ "texto": SEGREDO })).await);
    let dela = format!("/sigilosas/{feita}");
    vai_e_volta(&b, "PUT", &dela, json!({ "versao": 1, "texto": "Outra coisa" })).await;
    let v = certo(&b, "GET", &dela, json!({})).await;
    assert_eq!(v["texto"], SEGREDO);
    vai_e_volta(&b, "DELETE", &dela, json!({ "versao": v["versao"] })).await;
    assert_eq!(certo(&b, "GET", &dela, json!({})).await["texto"], SEGREDO);

    // O passo mais novo é a última volta. A gerência, que desfaz pelos outros, aqui não desfaz.
    let v = certo(&b, "GET", &dela, json!({})).await;
    certo(&b, "PUT", &dela, json!({ "versao": v["versao"], "texto": "De novo" })).await;
    let passo = b.passo(0).await;
    let (_, token) = colega(&b).await;
    let gerencia = b.casas[0].pessoas[&Gerencia].token.clone();
    for t in [&token, &gerencia] {
        let (st, r) = b.pede_com("lumiar", Some(t), "GET", &format!("/passos/{passo}/desfazer"), None).await;
        assert!(st != S::OK || r["pode"] == false, "{st} {r}");
    }
    assert_eq!(certo(&b, "GET", &dela, json!({})).await["texto"], "De novo");
}

/// A mesma banca com o cofre de um servidor de verdade, vindo de `SILVEA_COFRE`. O sorteado dos testes tem a identidade
/// da chave zerada, e escondia uma regra do banco que só aceitava essa.
fn com_chave(b: &mut apoio::Banca, segredo: &str) {
    let mut config = nucleo::Config::de_teste(b.app.config.banco_url.clone());
    config.cofre = Some(nucleo::cofre::Cofre::novo(segredo).unwrap());
    b.app = nucleo::App::novo(config, b.app.banco.clone());
    b.rotas = areas::rotas().with_state(b.app.clone());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn serve_com_qualquer_chave_e_com_a_troca_dela(dono: PgPool) {
    let mut b = banca(dono).await;
    let rota = format!("/pacientes/{}/sigilosas", b.casas[0].paciente);
    let chave = |n: u32| format!("{n:08x}").repeat(7) + "0123abcd";
    let mut primeira = String::new();
    for n in 1..=60 {
        com_chave(&mut b, &chave(n));
        let feita = id(&certo(&b, "POST", &rota, json!({ "texto": SEGREDO })).await);
        let dela = format!("/sigilosas/{feita}");
        certo(&b, "PUT", &dela, json!({ "versao": 1, "texto": "Mudei" })).await;
        assert_eq!(certo(&b, "GET", &dela, json!({})).await["texto"], "Mudei", "chave {n}");
        if n == 1 {
            primeira = dela;
        }
    }
    // 60 chaves passam por quase todos os começos possíveis: sem isso, a prova valeria pouco.
    let comecos = conta(&b, "select count(distinct left(cifra, 2)) from sigilosas").await;
    assert!(comecos >= 12, "só {comecos} começos");
    // Chave nova na frente e a antiga depois: o que já estava guardado continua abrindo.
    com_chave(&mut b, &format!("{},{}", chave(99), chave(1)));
    assert_eq!(certo(&b, "GET", &primeira, json!({})).await["texto"], "Mudei");
    // Sem a antiga, não abre, e o erro não conta nada.
    com_chave(&mut b, &chave(99));
    let r = quem_atende(&b, "GET", &primeira, json!({})).await;
    assert_eq!(codigo(&r), (500, "interno"));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn escrever_nao_avisa_as_outras_telas(dono: PgPool) {
    let b = banca(dono).await;
    let mut ouve = sqlx::postgres::PgListener::connect_with(&b.dono).await.unwrap();
    ouve.listen("silvea").await.unwrap();
    let p = b.casas[0].paciente;
    let feita =
        id(&certo(&b, "POST", &format!("/pacientes/{p}/sigilosas"), json!({ "texto": SEGREDO })).await);
    certo(&b, "PUT", &format!("/sigilosas/{feita}"), json!({ "versao": 1, "texto": "Mudei" })).await;
    let (st, _) = b.volta(0, Profissional, b.passo(0).await, "desfazer").await;
    assert_eq!(st, S::OK);
    // O primeiro aviso de uma ferramenta comum fecha a escuta: antes dele, nada de sigilosa passou.
    certo(&b, "POST", &format!("/pacientes/{p}/tratamentos"), json!({ "nome": "Ombro", "total": 2 })).await;
    loop {
        let n = tokio::time::timeout(std::time::Duration::from_secs(10), ouve.recv()).await.unwrap().unwrap();
        assert!(!n.payload().contains("sigilosa"), "{}", n.payload());
        if n.payload().contains("tratamento") {
            break;
        }
    }
}

/// A senha que outra pessoa deu abre a conta da psicóloga, e não a anotação dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn senha_dada_por_outra_pessoa_nao_abre_a_anotacao(dono: PgPool) {
    let b = banca(dono).await;
    let c = &b.casas[0];
    let rota = format!("/pacientes/{}/sigilosas", c.paciente);
    let feita = certo(&b, "POST", &rota, json!({ "texto": SEGREDO })).await;
    let dela = format!("/sigilosas/{}", id(&feita));
    let (ela, gerencia) = (c.pessoas[&Profissional].id, c.pessoas[&Gerencia].id);
    sqlx::query("insert into provas_pendentes (clinica_id, usuario_id, dada_por) values ($1, $2, $3)")
        .bind(c.id)
        .bind(ela)
        .bind(gerencia)
        .execute(&b.dono)
        .await
        .unwrap();
    let mapa = format!("/pacientes/{}/relacoes", c.paciente);
    for (metodo, rota, corpo) in [
        ("GET", &dela, None),
        ("PUT", &dela, Some(json!({ "versao": 1, "texto": "Troquei" }))),
        ("DELETE", &dela, Some(json!({ "versao": 1 }))),
        ("POST", &rota, Some(json!({ "texto": "Em nome dela" }))),
        ("GET", &mapa, None),
    ] {
        let (s, v) = b.pede(0, Profissional, metodo, rota, corpo).await;
        assert_eq!(
            (s, &v["erro"]["codigo"]),
            (S::FORBIDDEN, &json!("prove_que_e_voce")),
            "{metodo} {rota}: {v}"
        );
        assert!(!v.to_string().contains("irmão"));
    }
    sqlx::query("delete from provas_pendentes").execute(&b.dono).await.unwrap();
    assert_eq!(certo(&b, "GET", &dela, json!({})).await["texto"], SEGREDO);
}
