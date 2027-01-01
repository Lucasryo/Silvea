//! O console: o que falhou, quem mexeu, o que chama alguém e o que sai daqui.
#![allow(clippy::unwrap_used, clippy::panic)]
use apoio::{Banca, codigo_de};
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

mod comum;
use comum::{SENHA, banca, codigo, contrata, entra, liga};

/// O código muda a cada 30 segundos, e virar no meio da prova trocaria o assunto dela.
fn longe_da_virada() {
    let seg = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 30;
    if seg > 20 {
        std::thread::sleep(std::time::Duration::from_secs(30 - seg));
    }
}
async fn pede(b: &Banca, c: &str, metodo: &str, rota: &str, corpo: Option<Value>) -> (S, Value) {
    let (st, _, v) = b.pede_cru("painel", Some(c), metodo, rota, corpo).await;
    (st, v)
}
/// Pedido de quem não é tela: sem cookie, com chave, e a resposta como veio.
async fn texto(b: &Banca, slug: &str, chave: &str, rota: &str) -> (S, String) {
    let r = axum::http::Request::builder()
        .uri(rota)
        .header("host", format!("{slug}.localhost"))
        .header("authorization", format!("Bearer {chave}"))
        .body(axum::body::Body::empty())
        .unwrap();
    let r = tower::ServiceExt::oneshot(b.rotas.clone(), r).await.unwrap();
    let st = r.status();
    let t = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
    (st, String::from_utf8(t.to_vec()).unwrap())
}
async fn quebra(b: &Banca, vezes: usize) {
    for _ in 0..vezes {
        b.pede(0, Cargo::Gerencia, "GET", "/quebra/segredo-do-paciente", None).await;
    }
    plataforma::bate_ja(&b.app).await.unwrap();
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn papel_de_leitura_nao_muda_nada(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let papel = async |p: &str| {
        sqlx::query("update plataforma_usuarios set papel = $1").bind(p).execute(&b.dono).await.unwrap();
    };
    let (casa, id) = (b.casas[0].id, novo_id());
    let com_id = |r: &str| r.replace("{c}", &casa.to_string()).replace("{i}", &id.to_string());
    let v0 = json!({ "versao": 0 });
    // Corpo certo de propósito: o que barra é o papel, não o formato.
    let escritas = [
        (
            "POST",
            "/plataforma/clinicas",
            json!({ "nome": "Ipê", "slug": "ipe", "plano": "essencial", "area": "x", "responsavel": "L", "email": "l@x.y" }),
            "atendimento",
        ),
        ("PATCH", "/plataforma/clinicas/{c}", json!({ "versao": 1, "passo": 2 }), "atendimento"),
        ("POST", "/plataforma/clinicas/{c}/anotar", json!({ "texto": "Oi, tudo bem." }), "atendimento"),
        (
            "PUT",
            "/plataforma/clinicas/{c}/recursos/estoque",
            json!({ "versao": 0, "estado": "liberado" }),
            "atendimento",
        ),
        (
            "PUT",
            "/plataforma/recursos/estoque",
            json!({ "versao": 1, "alcance": "todas", "porcentagem": 100, "motivo": "x" }),
            "operacao",
        ),
        ("PUT", "/plataforma/planos/essencial", json!({}), "financeiro"),
        (
            "PUT",
            "/plataforma/cobranca/{c}/2026-12",
            json!({ "versao": 0, "situacao": "paga", "valor": 1 }),
            "financeiro",
        ),
        (
            "POST",
            "/plataforma/equipe",
            json!({ "nome": "Ari", "email": "a@b.c", "papel": "dono", "codigo": "000000" }),
            "dono",
        ),
        ("PATCH", "/plataforma/equipe/{i}", json!({ "ativo": false, "codigo": "000000" }), "dono"),
        (
            "POST",
            "/plataforma/comunicados",
            json!({ "texto": "x", "ate": "2999-01-01T00:00:00Z" }),
            "atendimento",
        ),
        ("POST", "/plataforma/comunicados/{i}/recolher", json!({}), "atendimento"),
        ("PATCH", "/plataforma/erros/{i}", v0.clone(), "operacao"),
        ("PATCH", "/plataforma/regras/disco", v0.clone(), "operacao"),
        (
            "POST",
            "/plataforma/incidentes",
            json!({ "titulo": "Internet fora", "texto": "Operadora", "nivel": "olhar" }),
            "operacao",
        ),
        ("PATCH", "/plataforma/incidentes/{i}", v0.clone(), "operacao"),
        (
            "POST",
            "/plataforma/incidentes/{i}/notas",
            json!({ "situacao": "investigando", "texto": "olhando" }),
            "operacao",
        ),
        (
            "POST",
            "/plataforma/canais",
            json!({ "nome": "x", "tipo": "slack", "endereco": "x", "nivel": "mal" }),
            "operacao",
        ),
        ("PATCH", "/plataforma/canais/{i}", v0.clone(), "operacao"),
        ("DELETE", "/plataforma/canais/{i}", json!({}), "operacao"),
        ("POST", "/plataforma/canais/{i}/provar", json!({}), "operacao"),
        (
            "POST",
            "/plataforma/chaves",
            json!({ "nome": "x", "alcance": ["erros"], "dias": 1, "codigo": "0" }),
            "dono",
        ),
        ("DELETE", "/plataforma/chaves/{i}", json!({}), "dono"),
    ];
    papel("leitura").await;
    for (m, r, v, _) in &escritas {
        assert_eq!(pede(&b, &c, m, &com_id(r), Some(v.clone())).await.0, S::FORBIDDEN, "leitura {m} {r}");
    }
    assert_eq!(pede(&b, &c, "GET", "/plataforma/eu", None).await.1["papel"], "leitura");
    // Cada papel passa da porta só no que é dele. O que vem depois da porta é assunto de outra prova.
    for p in ["operacao", "atendimento", "financeiro"] {
        papel(p).await;
        for (m, r, v, de) in &escritas {
            let st = pede(&b, &c, m, &com_id(r), Some(v.clone())).await.0;
            let dois = matches!(
                (p, *r),
                ("operacao", "/plataforma/clinicas/{c}/recursos/estoque")
                    | ("financeiro", "/plataforma/clinicas/{c}" | "/plataforma/clinicas/{c}/anotar")
            );
            if p == *de {
                assert_ne!(st, S::FORBIDDEN, "{p} {m} {r}");
            } else if !dois {
                assert_eq!(st, S::FORBIDDEN, "{p} {m} {r}");
            }
        }
    }
    // Quem cobra não mexe no andamento da clínica.
    let r = format!("/plataforma/clinicas/{casa}");
    let v = sqlx::query_scalar::<_, i32>("select versao from contratos where clinica_id = $1")
        .bind(casa)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(pede(&b, &c, "PATCH", &r, Some(json!({ "versao": v, "passo": 3 }))).await.0, S::FORBIDDEN);
    assert_eq!(pede(&b, &c, "PATCH", &r, Some(json!({ "versao": v, "dia_vence": 7 }))).await.0, S::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn auditoria_diz_de_onde_e_denuncia_quem_mexeu(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    for t in ["Ligar em janeiro.", "=1+1 quer desconto"] {
        let r = format!("/plataforma/clinicas/{}/anotar", b.casas[0].id);
        assert_eq!(pede(&b, &c, "POST", &r, Some(json!({ "texto": t }))).await.0, S::NO_CONTENT);
    }
    let r = pede(&b, &c, "GET", "/plataforma/historico/conferir", None).await.1;
    assert_eq!((&r["quebrou"], r["total"].as_i64().unwrap() >= 4), (&Value::Null, true), "{r}");
    let so = async |f: &str| {
        pede(&b, &c, "GET", &format!("/plataforma/historico?{f}"), None).await.1["itens"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(
        (so("assunto=clientes").await, so("assunto=acesso").await, so("busca=janeiro").await),
        (2, 2, 1)
    );
    assert_eq!((so("de=2999-01-01").await, so(&format!("clinica_id={}", b.casas[1].id)).await), (0, 0));
    assert_eq!(pede(&b, &c, "GET", "/plataforma/historico?assunto=x", None).await.0, S::UNPROCESSABLE_ENTITY);

    // Levar embora fica escrito, e o que alguém digitou não vira conta na planilha.
    let (st, _, _) = b
        .pede_cru(
            "painel",
            Some(&c),
            "POST",
            "/plataforma/exportar",
            Some(json!({ "o_que": "auditoria", "filtro": { "assunto": "clientes" } })),
        )
        .await;
    assert_eq!(st, S::OK);
    for o in ["registros", "uso"] {
        assert_eq!(pede(&b, &c, "POST", "/plataforma/exportar", Some(json!({ "o_que": o }))).await.0, S::OK);
    }
    assert_eq!(so("assunto=saida").await, 3);

    // Alguém com a senha do banco muda uma linha no meio, ou apaga: a conta aponta qual.
    let n: i64 =
        sqlx::query_scalar("select n from plataforma_historico where detalhe::text like '%janeiro%'")
            .fetch_one(&b.dono)
            .await
            .unwrap();
    // O banco recusa por conta própria. Quem é dono dele consegue desligar a recusa, e é aí que a corrente serve.
    let muda = "update plataforma_historico set detalhe = '{}' where n = ";
    assert!(sqlx::raw_sql(sqlx::AssertSqlSafe(format!("{muda}{n}"))).execute(&b.dono).await.is_err());
    sqlx::raw_sql("alter table plataforma_historico disable trigger user").execute(&b.dono).await.unwrap();
    sqlx::query("update plataforma_historico set detalhe = '{}' where n = $1")
        .bind(n)
        .execute(&b.dono)
        .await
        .unwrap();
    let r = pede(&b, &c, "GET", "/plataforma/historico/conferir", None).await.1;
    assert_eq!(r["quebrou"], n, "{r}");
    let t = pede(&b, &c, "GET", "/plataforma/seguranca", None).await.1["travas"][0].clone();
    assert_eq!((&t["titulo"], &t["certo"]), (&json!("Auditoria inteira"), &json!(false)), "{t}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn erro_junta_resolve_e_volta(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    quebra(&b, 4).await;
    let l = pede(&b, &c, "GET", "/plataforma/erros", None).await.1;
    let e = &l["itens"][0];
    assert_eq!(
        (l["itens"].as_array().unwrap().len(), &e["vezes"], &e["onde"], &e["clinicas"]),
        (1, &json!(4), &json!("GET /quebra/{id}"), &json!(1)),
        "{l}"
    );
    let tudo = async || {
        let mut t = l.to_string();
        for r in ["/plataforma/registros", "/plataforma/resumo"] {
            t += &pede(&b, &c, "GET", r, None).await.1.to_string();
        }
        t
    };
    let t = tudo().await;
    assert!(t.contains("campo") && !t.contains("Nair") && !t.contains("segredo-do-paciente"), "{t}");
    let r = format!("/plataforma/erros/{}", e["id"].as_str().unwrap());
    let muda = async |v: Value| pede(&b, &c, "PATCH", &r, Some(v)).await;
    let um = async || pede(&b, &c, "GET", &r, None).await.1;
    let v = um().await;
    assert_eq!((v["vezes_recentes"].as_array().unwrap().len(), &v["horas"][23]), (4, &json!(4)), "{v}");
    assert_eq!(muda(json!({ "versao": v["versao"], "dono": "eu" })).await.0, S::NO_CONTENT);
    assert_eq!(muda(json!({ "versao": v["versao"], "dono": "eu" })).await.0, S::CONFLICT);
    let v = um().await;
    assert_eq!((&v["dono"]["nome"], &v["passos"][0]["acao"]), (&json!("Sofia Lins"), &json!("assumiu_erro")));
    // Resolvido na próxima versão: a que está no ar ainda falha, e não reabre.
    muda(json!({ "versao": v["versao"], "estado": "resolvido", "na_proxima": true })).await;
    quebra(&b, 1).await;
    let v = um().await;
    assert_eq!((&v["estado"], &v["vezes"]), (&json!("resolvido"), &json!(5)), "{v}");
    // Resolvido agora: se acontecer de novo, volta e avisa.
    muda(json!({ "versao": v["versao"], "estado": "resolvido" })).await;
    quebra(&b, 1).await;
    let v = um().await;
    assert!(v["estado"] == "aberto" && v["voltou_em"].is_string(), "{v}");
    plataforma::confere_ja(&b.app).await.unwrap();
    let i = pede(&b, &c, "GET", "/plataforma/incidentes", None).await.1;
    assert!(
        i["itens"].as_array().unwrap().iter().any(|i| i["regra"] == "erro_voltou" && i["erro_id"] == v["id"]),
        "{i}"
    );
    // Ignorado não reabre nem chama.
    muda(json!({ "versao": v["versao"], "estado": "ignorado" })).await;
    quebra(&b, 1).await;
    assert_eq!(um().await["estado"], "ignorado");
}

/// Consulta demorada fica em Erros, à parte: não é erro novo, não abre alerta e não entra na primeira tela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn lentidao_nao_chama_ninguem(dono: PgPool) {
    use nucleo::diario::Origem::Tarefa;
    let b = banca(dono).await;
    let c = entra(&b).await;
    for _ in 0..400 {
        b.app.diario.tropeco(
            Tarefa,
            "slow statement: execution time exceeded alert threshold: select …",
            "sqlx::query",
            None,
            None,
        );
    }
    plataforma::bate_ja(&b.app).await.unwrap();
    plataforma::confere_ja(&b.app).await.unwrap();
    let l = pede(&b, &c, "GET", "/plataforma/erros", None).await.1["itens"].clone();
    assert_eq!((&l[0]["lento"], &l[0]["vezes"]), (&json!(true), &json!(400)), "{l}");
    let r = pede(&b, &c, "GET", "/plataforma/resumo", None).await.1;
    assert_eq!(
        (&r["erros"]["novos"], &r["erros"]["abertos"], &r["piores"]),
        (&json!(0), &json!(0), &json!([])),
        "{r}"
    );
    let i = pede(&b, &c, "GET", "/plataforma/incidentes", None).await.1;
    assert!(i["itens"].as_array().unwrap().iter().all(|i| i["erro_id"].is_null()), "{i}");
    // O que falha de verdade na mesma tarefa continua chamando, e o alerta leva o erro junto para a tela explicar.
    for _ in 0..400 {
        b.app.diario.tropeco(Tarefa, "a nota não andou: Banco: leitura", "recibos::fila", None, None);
    }
    plataforma::bate_ja(&b.app).await.unwrap();
    plataforma::confere_ja(&b.app).await.unwrap();
    let r = pede(&b, &c, "GET", "/plataforma/resumo", None).await.1;
    assert_eq!((&r["erros"]["novos"], &r["piores"][0]["onde"]), (&json!(1), &json!("recibos::fila")), "{r}");
    let leva = |i: &Value| i["erro"]["titulo"] == "a nota não andou: Banco: leitura";
    assert!(r["incidentes"].as_array().unwrap().iter().any(leva), "{r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tela_conta_que_quebrou_sem_levar_ninguem(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let t = json!({ "texto": "TypeError: leu \"Nair Coelho\" e x é undefined (reading 'nome')", "onde": "agenda",
        "pilha": "Agenda-x1:1:200\nhttps://lumiar/p/segredo:1:1" });
    assert_eq!(b.pede_com("lumiar", None, "POST", "/tropeco", Some(t.clone())).await.0, S::NO_CONTENT);
    assert_eq!(b.pede_com("ninguem", None, "POST", "/tropeco", Some(t.clone())).await.0, S::NOT_FOUND);
    assert_eq!(pede(&b, "", "POST", "/plataforma/tropeco", Some(t.clone())).await.0, S::NO_CONTENT);
    // Um caractere que o banco não guarda não leva embora o que os outros contaram.
    let torto = json!({ "texto": "caiu\u{0}", "onde": "agenda" });
    assert_eq!(b.pede_com("lumiar", None, "POST", "/tropeco", Some(torto)).await.0, S::NO_CONTENT);
    // Tela em laço: o servidor para de ouvir, e responde igual.
    for _ in 0..60 {
        assert_eq!(b.pede_com("aroeira", None, "POST", "/tropeco", Some(t.clone())).await.0, S::NO_CONTENT);
    }
    plataforma::bate_ja(&b.app).await.unwrap();
    let mut e = pede(&b, &c, "GET", "/plataforma/erros?origem=tela", None).await.1["itens"].clone();
    e.as_array_mut().unwrap().retain(|x| x["titulo"] != "caiu");
    assert_eq!(e.as_array().unwrap().len(), 1, "{e}");
    assert!(e[0]["vezes"].as_i64().unwrap() <= 62 && e[0]["vezes"].as_i64().unwrap() >= 32, "{e}");
    let v = pede(&b, &c, "GET", &format!("/plataforma/erros/{}", e[0]["id"].as_str().unwrap()), None).await.1;
    assert!(
        v["pilha"] == "Agenda-x1:1:200"
            && !v.to_string().contains("Nair")
            && !v.to_string().contains("segredo"),
        "{v}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn registro_filtra_e_acha_pelo_codigo(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    quebra(&b, 3).await;
    b.pede(1, Cargo::Recepcao, "GET", "/quebra/x", None).await;
    plataforma::bate_ja(&b.app).await.unwrap();
    let l = async |f: &str| pede(&b, &c, "GET", &format!("/plataforma/registros?{f}"), None).await.1;
    let t = l("nivel=erro").await;
    let i = t["itens"].as_array().unwrap();
    assert_eq!(i.len(), 4, "{t}");
    assert_eq!(t["pilhas"].as_array().unwrap().iter().map(|p| p["n"].as_i64().unwrap()).sum::<i64>(), 4);
    assert_eq!(t["opcoes"]["clinica"].as_array().unwrap().len(), 2);
    let casa = b.casas[1].id;
    assert_eq!(l(&format!("nivel=erro&clinica={casa}")).await["itens"].as_array().unwrap().len(), 1);
    let id = i[2]["id"].as_str().unwrap();
    let t = l(&format!("busca={}-{}", id[..4].to_uppercase(), id[4..8].to_uppercase())).await;
    assert!(t["itens"].as_array().unwrap().iter().any(|x| x["id"] == id), "{t}");
    // Ao vivo: só o que veio depois do último que se viu.
    let topo = l("nivel=erro").await["topo"].as_str().unwrap().replace('+', "%2B");
    assert_eq!(l(&format!("nivel=erro&depois={topo}")).await["itens"], json!([]));
    quebra(&b, 1).await;
    assert_eq!(l(&format!("nivel=erro&depois={topo}")).await["itens"].as_array().unwrap().len(), 1);
    assert_eq!(pede(&b, &c, "GET", "/plataforma/registros?nivel=x", None).await.0, S::UNPROCESSABLE_ENTITY);
    let r = pede(&b, &c, "GET", "/plataforma/rotas", None).await.1;
    let q = r["itens"].as_array().unwrap().iter().find(|r| r["rota"] == "GET /quebra/{id}").unwrap();
    assert_eq!((&q["pedidos"], &q["falhas"]), (&json!(5), &json!(5)), "{q}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn incidente_abre_fecha_e_so_publica_quando_mandam(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let publica = async || texto(&b, "lumiar", "", "/situacao").await.1;
    quebra(&b, 6).await;
    plataforma::confere_ja(&b.app).await.unwrap();
    plataforma::confere_ja(&b.app).await.unwrap();
    let lista = async || pede(&b, &c, "GET", "/plataforma/incidentes", None).await.1["itens"].clone();
    let l = lista().await;
    let acha = |l: &Value, r: &str| {
        l.as_array().unwrap().iter().filter(|i| i["regra"] == r).cloned().collect::<Vec<_>>()
    };
    assert_eq!(
        (acha(&l, "falhas").len(), acha(&l, "erro_novo").len()),
        (1, 1),
        "duas voltas, um incidente só: {l}"
    );
    // O alerta que veio de um defeito leva o defeito, para a tela dizer em português o que é.
    let erro = &acha(&l, "erro_novo")[0]["erro"];
    assert_eq!(erro["origem"], "servidor", "{l}");
    assert!(erro["titulo"].is_string() && acha(&l, "falhas")[0]["erro"].is_null(), "{l}");
    let i = acha(&l, "falhas")[0].clone();
    let rota = format!("/plataforma/incidentes/{}", i["id"].as_str().unwrap());
    assert_eq!(
        pede(&b, &c, "PATCH", &rota, Some(json!({ "versao": i["versao"], "assumir": true }))).await.0,
        S::NO_CONTENT
    );
    let nota = json!({ "situacao": "resolvido", "texto": "Pronto." });
    assert_eq!(codigo(&pede(&b, &c, "POST", &format!("{rota}/notas"), Some(nota)).await.1), "fecha_sozinho");
    // O sinal parou: cinco minutos depois fecha sozinho, e quem voltar logo é o mesmo.
    let passa = async || {
        sqlx::raw_sql("delete from plataforma_pulsos; delete from plataforma_erros_horas; update plataforma_erros set primeira = now() - interval '1 day', ultima = now() - interval '1 day'; \
            update plataforma_incidentes set visto_em = now() - interval '6 minutes'").execute(&b.dono).await.unwrap();
        plataforma::confere_ja(&b.app).await.unwrap();
    };
    passa().await;
    let l = lista().await;
    assert!(acha(&l, "falhas")[0]["fechou_em"].is_string(), "{l}");
    quebra(&b, 6).await;
    plataforma::confere_ja(&b.app).await.unwrap();
    let l = lista().await;
    assert_eq!((acha(&l, "falhas").len(), &acha(&l, "falhas")[0]["fechou_em"]), (1, &Value::Null));

    // Regra desligada não abre.
    pede(&b, &c, "PATCH", "/plataforma/regras/falhas", Some(json!({ "versao": 0, "ligada": false }))).await;
    assert_eq!(
        pede(&b, &c, "PATCH", "/plataforma/regras/falhas", Some(json!({ "versao": 0, "ligada": true })))
            .await
            .0,
        S::CONFLICT
    );
    assert_eq!(
        codigo(
            &pede(
                &b,
                &c,
                "PATCH",
                "/plataforma/regras/copia_parada",
                Some(json!({ "versao": 0, "limite": 3 }))
            )
            .await
            .1
        ),
        "limite_invalido"
    );

    // À mão, com o que a clínica pode ler. O que é só nosso não sai.
    let n = json!({ "titulo": "Internet da <operadora> instável", "texto": "Uma operadora está fora em Minas.", "nivel": "olhar", "publico": true });
    let (st, r) = pede(&b, &c, "POST", "/plataforma/incidentes", Some(n)).await;
    assert_eq!(st, S::CREATED, "{r}");
    let r = format!("/plataforma/incidentes/{}/notas", r["id"].as_str().unwrap());
    pede(
        &b,
        &c,
        "POST",
        &r,
        Some(json!({ "situacao": "identificado", "texto": "Culpa do fulano", "publico": false })),
    )
    .await;
    // A tela mostra primeiro o que se soube por último.
    let v = pede(&b, &c, "GET", "/plataforma/incidentes", None).await.1;
    let aberto = v["itens"].as_array().unwrap().iter().find(|i| i["regra"] == "manual").unwrap();
    assert_eq!(aberto["notas"][0]["texto"], "Culpa do fulano", "{aberto}");
    let t = publica().await;
    assert!(
        t.contains("Internet da &lt;operadora&gt;")
            && t.contains("Minas")
            && !t.contains("fulano")
            && !t.contains("falhando"),
        "{t}"
    );
    assert!(t.contains("Funcionando, com um aviso"));
    assert_eq!(
        pede(
            &b,
            &c,
            "POST",
            &r,
            Some(json!({ "situacao": "resolvido", "texto": "Voltou.", "publico": true }))
        )
        .await
        .0,
        S::NO_CONTENT
    );
    let l = lista().await;
    assert!(acha(&l, "manual")[0]["fechou_em"].is_string());
}

/// O título que a regra escreve é interno: contar às clínicas pede outro, e só ele sai na página.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn incidente_vai_para_fora_com_o_texto_de_fora(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let (c, ..) = liga(&b).await;
    quebra(&b, 6).await;
    plataforma::confere_ja(&b.app).await.unwrap();
    let l = pede(&b, &c, "GET", "/plataforma/incidentes", None).await.1["itens"].clone();
    let i = l.as_array().unwrap().iter().find(|i| i["regra"] == "falhas").unwrap();
    let rota = format!("/plataforma/incidentes/{}", i["id"].as_str().unwrap());
    let conta = async |v: Value| pede(&b, &c, "PATCH", &rota, Some(v)).await;
    let v = &i["versao"];
    assert_eq!(codigo(&conta(json!({ "versao": v, "publico": true })).await.1), "falta_titulo");
    let certo = json!({ "versao": v, "publico": true, "titulo": "A agenda está lenta" });
    assert_eq!(conta(certo).await.0, S::NO_CONTENT);
    let t = texto(&b, "lumiar", "", "/situacao").await.1;
    assert!(t.contains("A agenda está lenta") && !t.contains(i["titulo"].as_str().unwrap()), "{t}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chave_le_so_o_que_diz_e_acaba(dono: PgPool) {
    longe_da_virada();
    let b = banca(dono).await;
    contrata(&b).await;
    let (c, _, segredo) = liga(&b).await;
    quebra(&b, 1).await;
    let nova =
        |a: Value, cod: &str| Some(json!({ "nome": "Grafana", "alcance": a, "dias": 30, "codigo": cod }));
    assert_eq!(
        codigo(&pede(&b, &c, "POST", "/plataforma/chaves", nova(json!(["erros"]), "000000")).await.1),
        "codigo_errado"
    );
    assert_eq!(
        codigo(&pede(&b, &c, "POST", "/plataforma/chaves", nova(json!(["pacientes"]), "000000")).await.1),
        "alcance_invalido"
    );
    let (st, r) = pede(
        &b,
        &c,
        "POST",
        "/plataforma/chaves",
        nova(json!(["metricas", "auditoria"]), &codigo_de(&segredo, 1)),
    )
    .await;
    assert_eq!(st, S::CREATED, "{r}");
    let chave = r["chave"].as_str().unwrap().to_owned();
    let le = async |slug: &str, k: &str, rota: &str| texto(&b, slug, k, rota).await;
    // Máquina ocupada deixa um pedido lento, que também vira erro: o número é o do banco, e não sempre um.
    let abertos: i64 = sqlx::query_scalar("select count(*) from plataforma_erros where estado = 'aberto'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    let (st, t) = le("painel", &chave, "/plataforma/leitura/metricas").await;
    assert!(
        st == S::OK
            && abertos > 0
            && t.contains(&format!("silvea_erros_abertos {abertos}\n"))
            && t.contains("silvea_clinicas{situacao=\"ativa\"} 2"),
        "{t}"
    );
    assert_eq!(le("painel", &chave, "/plataforma/leitura/erros").await.0, S::FORBIDDEN);
    assert_eq!(le("painel", &chave, "/plataforma/clinicas").await.0, S::UNAUTHORIZED, "chave não é sessão");
    assert_eq!(le("lumiar", &chave, "/plataforma/leitura/metricas").await.0, S::NOT_FOUND);
    let (_, t) = le("painel", &chave, "/plataforma/leitura/auditoria?depois=1").await;
    let v: Value = serde_json::from_str(&t).unwrap();
    assert!(v["itens"][0]["n"].as_i64().unwrap() > 1 && !t.contains(&chave), "{t}");
    let l = pede(&b, &c, "GET", "/plataforma/chaves", None).await.1;
    assert!(l["itens"][0]["usos"].as_i64().unwrap() >= 3 && !l.to_string().contains(&chave), "{l}");
    sqlx::query("update plataforma_chaves set expira_em = now()").execute(&b.dono).await.unwrap();
    assert_eq!(le("painel", &chave, "/plataforma/leitura/metricas").await.0, S::UNAUTHORIZED);
    sqlx::query("update plataforma_chaves set expira_em = now() + interval '1 day'")
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(le("painel", &chave, "/plataforma/leitura").await.0, S::OK);
    let r = format!("/plataforma/chaves/{}", r["id"].as_str().unwrap());
    assert_eq!(pede(&b, &c, "DELETE", &r, None).await.0, S::NO_CONTENT);
    assert_eq!(le("painel", &chave, "/plataforma/leitura").await.0, S::UNAUTHORIZED);
    for k in ["", "slv_", &format!("slv_{}", "a".repeat(64))] {
        assert_eq!(le("painel", k, "/plataforma/leitura").await.0, S::UNAUTHORIZED);
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn canal_recebe_o_aviso_e_guarda_o_endereco_fechado(dono: PgPool) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let porta = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endereco = format!("http://{}/gancho/segredo", porta.local_addr().unwrap());
    let (manda, mut chega) = tokio::sync::mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = porta.accept().await {
            let mut t = String::new();
            let mut p = [0u8; 4096];
            // O corpo pode vir num pacote depois do cabeçalho.
            while !t.trim_end().ends_with('}') {
                match s.read(&mut p).await {
                    Ok(n) if n > 0 => t.push_str(&String::from_utf8_lossy(&p[..n])),
                    _ => break,
                }
            }
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n").await;
            let _ = manda.send(t);
        }
    });
    let n = json!({ "nome": "Plantão", "tipo": "slack", "endereco": endereco, "nivel": "mal" });
    let (st, r) = pede(&b, &c, "POST", "/plataforma/canais", Some(n)).await;
    assert_eq!(st, S::CREATED, "{r}");
    let l = pede(&b, &c, "GET", "/plataforma/canais", None).await.1;
    assert!(!l.to_string().contains("gancho"), "{l}");
    let guardado: Vec<u8> =
        sqlx::query_scalar("select segredo from plataforma_canais").fetch_one(&b.dono).await.unwrap();
    assert!(!String::from_utf8_lossy(&guardado).contains("gancho"));
    let rota = format!("/plataforma/canais/{}", r["id"].as_str().unwrap());
    assert_eq!(pede(&b, &c, "POST", &format!("{rota}/provar"), None).await.1["chegou"], true);
    assert!(chega.recv().await.unwrap().contains("teste do painel"));
    quebra(&b, 6).await;
    plataforma::confere_ja(&b.app).await.unwrap();
    let t = chega.recv().await.unwrap();
    assert!(t.contains("Muitos pedidos falhando") && !t.contains("Lumiar") && !t.contains("lumiar"), "{t}");
    // O canal quer só o que é grave: o erro novo fica no painel. E o mesmo incidente não avisa duas vezes.
    plataforma::confere_ja(&b.app).await.unwrap();
    assert!(chega.try_recv().is_err());
    assert_eq!(pede(&b, &c, "DELETE", &rota, None).await.0, S::NO_CONTENT);
}

/// Um canal que obedece: responde 200 ou 500, conforme mandarem, e devolve o que ouviu.
async fn canal(
    b: &Banca,
    c: &str,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicBool>, tokio::sync::mpsc::UnboundedReceiver<String>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let porta = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endereco = format!("http://{}/gancho", porta.local_addr().unwrap());
    let no_ar = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let (manda, chega) = tokio::sync::mpsc::unbounded_channel::<String>();
    let vale = no_ar.clone();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = porta.accept().await {
            let mut t = String::new();
            let mut p = [0u8; 4096];
            while !t.trim_end().ends_with('}') {
                match s.read(&mut p).await {
                    Ok(n) if n > 0 => t.push_str(&String::from_utf8_lossy(&p[..n])),
                    _ => break,
                }
            }
            let certo = vale.load(std::sync::atomic::Ordering::SeqCst);
            let st = if certo { "200 OK" } else { "500 Fora" };
            let r = format!("HTTP/1.1 {st}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            let _ = s.write_all(r.as_bytes()).await;
            if certo {
                let _ = manda.send(t);
            }
        }
    });
    let n = json!({ "nome": "Plantão", "tipo": "slack", "endereco": endereco, "nivel": "mal" });
    let (st, r) = pede(b, c, "POST", "/plataforma/canais", Some(n)).await;
    assert_eq!(st, S::CREATED, "{r}");
    (r["id"].as_str().unwrap().to_owned(), no_ar, chega)
}

/// O canal fora do ar por um minuto não pode engolir o único aviso. E um canal mudo é, ele mesmo, um problema.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn aviso_que_falhou_e_tentado_de_novo(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let (_, no_ar, mut chega) = canal(&b, &c).await;
    no_ar.store(false, std::sync::atomic::Ordering::SeqCst);
    quebra(&b, 6).await;
    let confere = async || plataforma::confere_ja(&b.app).await.unwrap();
    let espera = async || {
        let q = "select tentativas, round(extract(epoch from proxima_em - now()) / 60)::int from plataforma_envios";
        sqlx::query_as::<_, (i32, i32)>(q).fetch_all(&b.dono).await.unwrap()
    };
    let venceu = async || {
        sqlx::query("update plataforma_envios set proxima_em = now()").execute(&b.dono).await.unwrap()
    };
    confere().await;
    assert_eq!(espera().await, [(1, 1)], "não chegou: espera um minuto");
    confere().await;
    assert_eq!(espera().await, [(1, 1)], "antes da hora não insiste");
    for certo in [(2, 2), (3, 4)] {
        venceu().await;
        confere().await;
        assert_eq!(espera().await, [certo], "a espera dobra");
    }
    let l = pede(&b, &c, "GET", "/plataforma/incidentes", None).await.1;
    confere().await;
    let mudo = pede(&b, &c, "GET", "/plataforma/incidentes", None).await.1;
    assert!(
        mudo.to_string().contains("canal_mudo") && !l["itens"].to_string().contains("canal_mudo"),
        "{mudo}"
    );
    no_ar.store(true, std::sync::atomic::Ordering::SeqCst);
    venceu().await;
    confere().await;
    assert!(chega.recv().await.unwrap().contains("Muitos pedidos falhando"));
    sqlx::query("delete from plataforma_envios where incidente_id in (select id from plataforma_incidentes where regra = 'canal_mudo')")
        .execute(&b.dono).await.unwrap();
    assert!(espera().await.is_empty(), "chegou, sai da fila");
}

/// Grave que ninguém viu lembra, cada vez mais espaçado. Quem diz que viu cala a insistência, e fica o nome.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_grave_lembra_ate_alguem_dizer_que_viu(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let (_, _, mut chega) = canal(&b, &c).await;
    let confere = async || plataforma::confere_ja(&b.app).await.unwrap();
    let passa = async |t: &str| {
        let q = format!(
            "update plataforma_incidentes set avisou_abriu = avisou_abriu - interval '{t}', lembrou_em = lembrou_em - interval '{t}', \
            viu_em = viu_em - interval '{t}'"
        );
        sqlx::query(sqlx::AssertSqlSafe(q)).execute(&b.dono).await.unwrap();
    };
    quebra(&b, 6).await;
    confere().await;
    assert!(chega.recv().await.unwrap().contains("Precisa de alguém agora"));
    passa("29 minutes").await;
    confere().await;
    assert!(chega.try_recv().is_err(), "ainda não");
    passa("2 minutes").await;
    confere().await;
    let t = chega.recv().await.unwrap();
    assert!(t.contains("ninguém disse que viu") && t.contains("Muitos pedidos falhando"), "{t}");
    passa("31 minutes").await;
    confere().await;
    assert!(chega.try_recv().is_err(), "a segunda vez é só depois de uma hora");
    passa("30 minutes").await;
    confere().await;
    assert!(chega.recv().await.unwrap().contains("ninguém disse que viu"));

    let acha = async || {
        let l = pede(&b, &c, "GET", "/plataforma/incidentes", None).await.1;
        l["itens"].as_array().unwrap().iter().find(|i| i["regra"] == "falhas").unwrap().clone()
    };
    let i = acha().await;
    let rota = format!("/plataforma/incidentes/{}", i["id"].as_str().unwrap());
    assert_eq!(
        pede(&b, &c, "PATCH", &rota, Some(json!({ "versao": i["versao"], "vi": true }))).await.0,
        S::NO_CONTENT
    );
    let i = acha().await;
    assert!(i["viu_em"].is_string() && i["viu_por"] == "Sofia Lins" && i["assumido_em"].is_null(), "{i}");
    let h = pede(&b, &c, "GET", "/plataforma/historico", None).await.1;
    assert!(h.to_string().contains("viu_incidente"), "{h}");
    passa("11 hours").await;
    confere().await;
    assert!(chega.try_recv().is_err(), "alguém já sabe");
    passa("2 hours").await;
    confere().await;
    assert!(chega.recv().await.unwrap().contains("Continua"), "meio dia depois, ainda aberto");
}

/// Sem canal que já tenha recebido algo, ou sem a batida de fora, a trava fica aberta e diz o que falta.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_casa_so_fecha_com_alguem_para_avisar(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let trava = async || {
        let l = pede(&b, &c, "GET", "/plataforma/seguranca", None).await.1;
        l["travas"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["titulo"] == "Alguém recebe o aviso")
            .unwrap()
            .clone()
    };
    let t = trava().await;
    assert!(t["certo"] == false && t["texto"].as_str().unwrap().contains("canal"), "{t}");
    let (id, _, _chega) = canal(&b, &c).await;
    assert_eq!(trava().await["certo"], false, "ligado não é provado");
    pede(&b, &c, "POST", &format!("/plataforma/canais/{id}/provar"), None).await;
    let t = trava().await;
    assert!(t["certo"] == false && t["texto"].as_str().unwrap().contains("batida"), "{t}");
    sqlx::query("insert into plataforma_marcas (nome, certo) values ('batida', true)")
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(trava().await["certo"], true);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn encerra_a_sessao_de_quem_ficou_dentro(dono: PgPool) {
    longe_da_virada();
    let b = banca(dono).await;
    let (c, _, segredo) = liga(&b).await;
    let passe = b
        .pede_cru(
            "painel",
            None,
            "POST",
            "/plataforma/entrar",
            Some(json!({ "email": "sofia@silvea.exemplo", "senha": SENHA })),
        )
        .await
        .2["passe"]
        .clone();
    let (st, h, r) = comum::com_codigo(&b, &passe, &codigo_de(&segredo, 1)).await;
    assert_eq!(st, S::OK, "{r}");
    let outra = h["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned();
    let s = pede(&b, &c, "GET", "/plataforma/seguranca", None).await.1;
    let l = s["sessoes"].as_array().unwrap();
    assert_eq!((l.len(), &l[0]["esta"], &l[1]["esta"]), (2, &json!(true), &json!(false)), "{s}");
    assert_eq!(pede(&b, &outra, "GET", "/plataforma/eu", None).await.0, S::OK);
    let r = format!("/plataforma/sessoes/{}", l[1]["id"].as_str().unwrap());
    assert_eq!(pede(&b, &c, "DELETE", &r, None).await.0, S::NO_CONTENT);
    assert_eq!(pede(&b, &outra, "GET", "/plataforma/eu", None).await.0, S::UNAUTHORIZED);
    assert_eq!(pede(&b, &c, "DELETE", "/plataforma/sessoes/outras", None).await.1["encerradas"], 0);
    assert_eq!(pede(&b, &c, "GET", "/plataforma/eu", None).await.0, S::OK);
}

/// Um dia com um buraco de dez minutos perde só o que passou dos dois que uma troca de versão leva.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn dia_conta_o_tempo_fora_do_ar(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    sqlx::query(
        "insert into plataforma_pulsos (servidor, minuto, versao, pedidos, falhas, recusas, lentos, p95_ms, banco_ms, telas, vagas_livres, conexoes, conexoes_livres) \
         select 'um', m, 'v1', 10, 0, 0, 0, 20, 1, 1, 1, 1, 1 from (select ((now() at time zone 'America/Sao_Paulo')::date - 1)::timestamp at time zone 'America/Sao_Paulo' \
           + make_interval(mins => g) as m from generate_series(0, 1439) g where g not between 600 and 609) x",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    plataforma::confere_ja(&b.app).await.unwrap();
    let r = pede(&b, &c, "GET", "/plataforma/saude", None).await.1;
    let d = &r["dias"][0];
    assert_eq!((&d["pedidos"], &d["fora"]), (&json!(14300), &json!(9)), "{}", r["dias"]);
}

/// O registro de quem atende chega sozinho ao painel, só com nome, conselho e número, e volta a esperar quando muda.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_registro_de_conselho_espera_gente_conferir(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let (casa, prof) = (b.casas[0].id, b.casas[0].profissional);
    let grava = async |numero: &'static str| {
        sqlx::query("insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf) values ($1, $2, 'CRM', $3, 'SP') \
             on conflict (clinica_id, profissional_id) do update set numero = excluded.numero")
            .bind(casa).bind(prof).bind(numero).execute(&b.dono).await.unwrap();
    };
    grava("123456").await;
    let lista =
        async || pede(&b, &c, "GET", "/plataforma/registros-de-conselho", None).await.1["itens"].clone();
    let l = lista().await;
    assert_eq!(
        (l.as_array().unwrap().len(), &l[0]["numero"], &l[0]["certo"]),
        (1, &json!("123456"), &Value::Null),
        "{l}"
    );
    let rota = format!("/plataforma/registros-de-conselho/{casa}/{prof}");
    let diz = |n: &str, certo: bool| Some(json!({ "numero": n, "certo": certo }));
    grava("654321").await;
    assert_eq!(
        pede(&b, &c, "POST", &rota, diz("123456", true)).await.0,
        S::CONFLICT,
        "mudou enquanto a pessoa lia"
    );
    assert_eq!(pede(&b, &c, "POST", &rota, diz("654321", false)).await.0, S::NO_CONTENT);
    assert_eq!(lista().await[0]["certo"], false, "o que não confere continua à vista");
    assert_eq!(pede(&b, &c, "POST", &rota, diz("654321", true)).await.0, S::NO_CONTENT);
    assert_eq!(lista().await, json!([]));
    let volta = Some(json!({ "numero": "654321", "certo": null }));
    assert_eq!(pede(&b, &c, "POST", &rota, volta).await.0, S::NO_CONTENT);
    assert_eq!(lista().await[0]["certo"], Value::Null, "toque errado volta para a fila");
    grava("111111").await;
    assert_eq!(lista().await[0]["certo"], Value::Null, "mudou o número, confere de novo");
    let outra = format!("/plataforma/registros-de-conselho/{}/{prof}", b.casas[1].id);
    assert_eq!(pede(&b, &c, "POST", &outra, diz("111111", true)).await.0, S::NOT_FOUND);
}

/// Quem perdeu o PIN e espera aparece no painel, só com nome, cargo e registro. A Silvea para a espera, e a conta sai de todo lugar.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_silvea_ve_e_para_a_espera_de_um_pin(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let casa = &b.casas[0];
    let medica = casa.pessoas[&Cargo::Profissional].id;
    sqlx::query("insert into provas_pendentes (clinica_id, usuario_id, dada_por, libera_em) values ($1, $2, $3, now() + interval '72 hours')")
        .bind(casa.id).bind(medica).bind(casa.pessoas[&Cargo::Gerencia].id).execute(&b.dono).await.unwrap();
    let lista = async || pede(&b, &c, "GET", "/plataforma/esperas", None).await.1["itens"].clone();
    let l = lista().await;
    assert_eq!(l.as_array().unwrap().len(), 1, "{l}");
    assert_eq!(
        (&l[0]["id"], &l[0]["clinica_id"], &l[0]["cargo"], &l[0]["por"]),
        (&json!(medica), &json!(casa.id), &json!("Profissional"), &json!("Gerencia")),
        "{l}"
    );
    let rota = |casa: uuid::Uuid| format!("/plataforma/esperas/{casa}/{medica}/cancelar");
    assert_eq!(pede(&b, &c, "POST", &rota(b.casas[1].id), None).await.0, S::CONFLICT, "só na clínica dela");
    sqlx::query("update plataforma_usuarios set papel = 'leitura'").execute(&b.dono).await.unwrap();
    assert_eq!(pede(&b, &c, "POST", &rota(casa.id), None).await.0, S::FORBIDDEN, "quem só lê não para");
    sqlx::query("update plataforma_usuarios set papel = 'dono'").execute(&b.dono).await.unwrap();
    assert_eq!(lista().await.as_array().unwrap().len(), 1);

    assert_eq!(pede(&b, &c, "POST", &rota(casa.id), None).await.0, S::NO_CONTENT);
    assert_eq!(lista().await, json!([]));
    assert_eq!(pede(&b, &c, "POST", &rota(casa.id), None).await.0, S::CONFLICT, "já parou");
    let (falta, telas, avisos, historia): (bool, i64, i64, i64) = sqlx::query_as(
        "select exists (select from provas_pendentes where usuario_id = $1 and libera_em is null), \
           (select count(*) from sessoes where usuario_id = $1), \
           (select count(*) from avisos_da_conta where usuario_id = $1 and tipo = 'espera_cancelada'), \
           (select count(*) from auditoria where alvo_id = $1 and acao = 'cancelou_espera')",
    )
    .bind(medica)
    .fetch_one(&b.dono)
    .await
    .unwrap();
    assert_eq!((falta, telas, avisos, historia), (true, 0, 1, 1), "a prova continua faltando");
}

/// "Já vi" vale para o que se viu. O mesmo problema com outro número continua calado; piorou, ou apareceu outro, avisa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_ja_viu_sabe_quando_piora(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let (_, _, mut chega) = canal(&b, &c).await;
    let confere = async || plataforma::confere_ja(&b.app).await.unwrap();
    let vigia = async |achou: &str| {
        sqlx::query(
            "insert into plataforma_marcas (nome, quando, certo, detalhe, numero) values ('vigia', now(), false, $1, 86) \
             on conflict (nome) do update set quando = now(), detalhe = excluded.detalhe",
        )
        .bind(achou)
        .execute(&b.dono)
        .await
        .unwrap();
        confere().await;
    };
    let falhas = async |quantas: i32| {
        sqlx::query(
            "insert into plataforma_pulsos (servidor, minuto, versao, pedidos, falhas, recusas, lentos, p95_ms, banco_ms, telas, vagas_livres, conexoes, conexoes_livres) \
               values ('prova', date_trunc('minute', now()), 'v1', 1000, $1, 0, 0, 1, 1, 1, 1, 1, 1) \
             on conflict (servidor, minuto) do update set falhas = excluded.falhas",
        )
        .bind(quantas)
        .execute(&b.dono)
        .await
        .unwrap();
        confere().await;
    };
    let ja_vi = async || {
        let l = pede(&b, &c, "GET", "/plataforma/incidentes", None).await.1;
        for i in l["itens"].as_array().unwrap().iter().filter(|i| i["fechou_em"].is_null()) {
            let rota = format!("/plataforma/incidentes/{}", i["id"].as_str().unwrap());
            let v = json!({ "versao": i["versao"], "vi": true });
            assert_eq!(pede(&b, &c, "PATCH", &rota, Some(v)).await.0, S::NO_CONTENT);
        }
    };
    vigia("disco com 86% em uso").await;
    assert!(chega.recv().await.unwrap().contains("86%"));
    ja_vi().await;
    vigia("disco com 87% em uso").await;
    assert!(chega.try_recv().is_err(), "o mesmo, com outro número");
    vigia("disco com 87% em uso; o https não responde").await;
    let t = chega.recv().await.unwrap();
    assert!(t.contains("o https não responde") && !t.contains("disco com"), "{t}");
    ja_vi().await;

    falhas(20).await;
    assert!(chega.recv().await.unwrap().contains("20 de"));
    falhas(25).await;
    assert!(chega.try_recv().is_err());
    ja_vi().await;
    falhas(28).await;
    assert!(chega.try_recv().is_err(), "a mesma ordem de grandeza");
    falhas(600).await;
    assert!(chega.recv().await.unwrap().contains("600 de"), "de 3% para 60%");
    falhas(700).await;
    assert!(chega.try_recv().is_err(), "uma vez por degrau");
    ja_vi().await;
    falhas(20).await;
    falhas(650).await;
    assert!(chega.try_recv().is_err(), "melhorou e voltou ao que já se viu");
}
