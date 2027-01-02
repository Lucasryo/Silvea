#![allow(clippy::unwrap_used)]
use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id, senha, sessao::novo_token};
use serde_json::{Value, json};
use sqlx::PgPool;

fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}
async fn banca(dono: PgPool) -> Banca {
    let b =
        Banca::com_motor(dono, identidade::rotas().merge(identidade::rota_de_entrar()), identidade::area())
            .await;
    let h = senha::embaralha("senha de antes".into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
    b
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn troca_o_pin(dono: PgPool) {
    let b = banca(dono).await;
    let pin = async |senha: &str, pin: &str| {
        let (st, v) = b
            .pede(
                0,
                Cargo::Profissional,
                "PUT",
                "/eu/pin",
                Some(json!({ "senha": senha, "pin": pin, "pin_antigo": apoio::PIN })),
            )
            .await;
        (st, codigo(&v).to_owned())
    };
    for errado in ["123", "1234567", "12a4", "１２３４"] {
        assert_eq!(pin("senha de antes", errado).await, (S::UNPROCESSABLE_ENTITY, "pin_invalido".into()));
    }
    assert_eq!(pin("outra senha", "8642").await, (S::UNPROCESSABLE_ENTITY, "senha_errada".into()));
    assert_eq!(pin("senha de antes", "8642").await.0, S::NO_CONTENT);
    let guardado: String = sqlx::query_scalar("select pin_hash from usuarios where id = $1")
        .bind(b.casas[0].pessoas[&Cargo::Profissional].id)
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert!(senha::confere("8642".into(), Some(guardado)).await.unwrap());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn troca_a_senha_e_fecha_as_outras_sessoes(dono: PgPool) {
    let b = banca(dono).await;
    let casa = &b.casas[0];
    let (outra, resumo) = novo_token().unwrap();
    sqlx::query("insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $2, $3, now() + interval '1 hour')")
        .bind(casa.id).bind(resumo.as_slice()).bind(casa.pessoas[&Cargo::Recepcao].id).execute(&b.dono).await.unwrap();
    assert_eq!(b.pede_com("lumiar", Some(&outra), "GET", "/eu", None).await.0, S::OK);

    let troca = async |atual: &str, nova: &str| {
        let (st, v) = b
            .pede(0, Cargo::Recepcao, "PUT", "/eu/senha", Some(json!({ "atual": atual, "nova": nova })))
            .await;
        (st, codigo(&v).to_owned())
    };
    assert_eq!(troca("senha de antes", "curta").await.1, "senha_fraca");
    assert_eq!(troca("senha de antes", "senha de antes").await.1, "senha_igual");
    assert_eq!(troca("errada", "senha de agora").await.1, "senha_errada");
    assert_eq!(troca("senha de antes", "senha de agora").await.0, S::NO_CONTENT);
    assert_eq!(b.pede_com("lumiar", Some(&outra), "GET", "/eu", None).await.0, S::UNAUTHORIZED);
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, S::OK, "quem trocou continua dentro");
    // Com a sessão na mão, tentar a senha sem parar também prende.
    for _ in 0..5 {
        assert_eq!(troca("chute", "senha de amanhã").await.1, "senha_errada");
    }
    assert_eq!(troca("senha de agora", "senha de amanhã").await.0, S::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn historico_em_paginas_filtros_e_vizinho(dono: PgPool) {
    let b = banca(dono).await;
    let casa = &b.casas[0];
    let (g, alvo) = (casa.pessoas[&Cargo::Gerencia].id, novo_id());
    for i in 0..120 {
        sqlx::query("insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) values ($1, $2, $3, 'teste', 'nada', $4)")
            .bind(casa.id).bind(novo_id()).bind((i % 2 == 0).then_some(g)).bind((i % 10 == 0).then_some(alvo))
            .execute(&b.dono).await.unwrap();
    }
    let (mut cursor, mut vistos, mut paginas) = (String::new(), std::collections::BTreeSet::new(), 0);
    loop {
        let (st, l) = b.pede(0, Cargo::Gerencia, "GET", &format!("/auditoria{cursor}"), None).await;
        assert_eq!(st, S::OK);
        vistos.extend(l["itens"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_owned()));
        paginas += 1;
        match l["cursor"].as_str() {
            Some(c) => cursor = format!("?cursor={c}"),
            None => break,
        }
    }
    assert_eq!((vistos.len(), paginas), (120, 3));
    let conta = async |f: String| {
        b.pede(0, Cargo::Gerencia, "GET", &f, None).await.1["itens"].as_array().unwrap().len()
    };
    assert_eq!(conta(format!("/auditoria?alvo_id={alvo}")).await, 12);
    assert_eq!(conta(format!("/auditoria?alvo_id={alvo}&usuario_id={g}")).await, 12);
    assert_eq!(conta(format!("/auditoria?usuario_id={}", novo_id())).await, 0);
    assert_eq!(
        b.pede(1, Cargo::Gerencia, "GET", &format!("/auditoria?alvo_id={alvo}"), None).await.1["itens"],
        json!([])
    );
    assert_eq!(
        b.pede(0, Cargo::Gerencia, "GET", "/auditoria?cursor=nada", None).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    for c in [Cargo::Recepcao, Cargo::Profissional, Cargo::Enfermagem, Cargo::Financeiro] {
        assert_eq!(b.pede(0, c, "GET", "/auditoria", None).await.0, S::FORBIDDEN);
        assert_eq!(b.pede(0, c, "GET", "/auditoria/acoes", None).await.0, S::FORBIDDEN);
    }

    // De quem se fala, com nome. A ação filtra, e a lista de ações é só a da casa.
    let (r, pac) = (casa.pessoas[&Cargo::Recepcao].id, casa.paciente);
    for (acao, tipo, id) in [
        ("mudou_acesso", "usuario", r),
        ("juntou", "paciente", pac),
        ("mudou_acesso", "usuario", b.casas[1].pessoas[&Cargo::Recepcao].id),
    ] {
        sqlx::query("insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) values ($1, $2, $3, $4, $5, $6)")
            .bind(casa.id).bind(novo_id()).bind(g).bind(acao).bind(tipo).bind(id).execute(&b.dono).await.unwrap();
    }
    let le = async |casa: usize, f: &str| b.pede(casa, Cargo::Gerencia, "GET", f, None).await.1;
    assert_eq!(le(0, "/auditoria/acoes").await["itens"], json!(["juntou", "mudou_acesso", "teste"]));
    assert_eq!(le(1, "/auditoria/acoes").await["itens"], json!([]));
    let l = le(0, "/auditoria?acao=mudou_acesso").await;
    assert_eq!(l["itens"].as_array().unwrap().len(), 2);
    assert_eq!(
        (&l["itens"][0]["alvo_nome"], &l["itens"][1]["alvo_nome"]),
        (&Value::Null, &json!("Recepcao")),
        "o nome da vizinha não aparece"
    );
    let l = le(0, "/auditoria?acao=juntou").await;
    assert_eq!(
        (&l["itens"][0]["alvo_nome"], &l["itens"][0]["paciente"]["id"]),
        (&l["itens"][0]["paciente"]["nome"], &json!(pac))
    );
    assert!(l["itens"][0]["alvo_nome"].is_string());
    // Tudo sobre uma pessoa: a ficha e o que é dela, sem misturar com o resto nem com a vizinha.
    let exame = novo_id();
    sqlx::query("insert into exames (clinica_id, id, paciente_id, nome, feito_em, registrado_por) values ($1, $2, $3, 'Hemograma', current_date, $4)")
        .bind(casa.id).bind(exame).bind(pac).bind(g).execute(&b.dono).await.unwrap();
    sqlx::query("insert into auditoria (clinica_id, id, usuario_id, acao, alvo, alvo_id) values ($1, $2, $3, 'registrou_exame', 'exame', $4)")
        .bind(casa.id).bind(novo_id()).bind(g).bind(exame).execute(&b.dono).await.unwrap();
    let l = le(0, &format!("/auditoria?paciente_id={pac}")).await;
    let acoes: Vec<_> = l["itens"].as_array().unwrap().iter().map(|x| x["acao"].as_str().unwrap()).collect();
    assert_eq!(acoes, ["registrou_exame", "juntou"], "{l}");
    assert_eq!(l["itens"][0]["paciente"]["id"], json!(pac));
    assert_eq!(le(1, &format!("/auditoria?paciente_id={pac}")).await["itens"], json!([]));
    // Quem lê o histórico e não pode ver a ficha não aprende o nome do paciente por aqui.
    sqlx::query("update usuarios set permissoes_menos = $2 where id = $1")
        .bind(g)
        .bind(1_i64 << (nucleo::Permissao::VerFichaPaciente as u32))
        .execute(&b.dono)
        .await
        .unwrap();
    b.app.esquece_pessoa(casa.id, g).await;
    let l = le(0, "/auditoria?acao=juntou").await;
    assert_eq!((&l["itens"][0]["alvo_nome"], &l["itens"][0]["paciente"]), (&Value::Null, &Value::Null));
    assert_eq!(
        b.pede(0, Cargo::Gerencia, "GET", &format!("/auditoria?paciente_id={pac}"), None).await.0,
        S::FORBIDDEN
    );
}

/// A trava da tela: confere a pessoa da sessão, e mais ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn destrava_a_tela(dono: PgPool) {
    let b = banca(dono).await;
    let r = Cargo::Recepcao;
    let confere = async |casa: usize, c: Cargo, corpo: Value| {
        let (st, v) = b.pede(casa, c, "POST", "/eu/conferir", Some(corpo)).await;
        (st.as_u16(), codigo(&v).to_owned())
    };
    let certo = (204, String::new());
    assert_eq!(confere(0, r, json!({ "pin": apoio::PIN })).await, certo);
    assert_eq!(confere(0, r, json!({ "senha": "senha de antes" })).await, certo);
    for ruim in [json!({}), json!({ "pin": apoio::PIN, "senha": "senha de antes" })] {
        assert_eq!(confere(0, r, ruim).await, (422, "pedido_invalido".into()));
    }
    assert_eq!(
        b.pede_com("lumiar", None, "POST", "/eu/conferir", Some(json!({ "pin": apoio::PIN }))).await.0,
        S::UNAUTHORIZED
    );
    // A sessão de uma clínica não vale no endereço da outra.
    let token = &b.casas[0].pessoas[&r].token;
    assert_eq!(
        b.pede_com("aroeira", Some(token), "POST", "/eu/conferir", Some(json!({ "pin": apoio::PIN })))
            .await
            .0,
        S::UNAUTHORIZED
    );

    // Acertar zera a conta: quatro erros e um acerto, duas vezes, não prendem.
    for (campo, bom, erro) in [("pin", apoio::PIN, "pin_errado"), ("senha", "senha de antes", "senha_errada")]
    {
        for _ in 0..2 {
            for _ in 0..4 {
                assert_eq!(confere(0, r, json!({ (campo): "0000" })).await, (422, erro.into()));
            }
            assert_eq!(confere(0, r, json!({ (campo): bom })).await, certo);
        }
        for _ in 0..5 {
            assert_eq!(confere(0, r, json!({ (campo): "0000" })).await, (422, erro.into()));
        }
        assert_eq!(confere(0, r, json!({ (campo): bom })).await, (429, "muitas_tentativas".into()));
        // Preso é a pessoa: a colega e a vizinha seguem.
        assert_eq!(confere(0, Cargo::Financeiro, json!({ (campo): bom })).await, certo);
        assert_eq!(confere(1, r, json!({ (campo): bom })).await, certo);
    }
    sqlx::query("update usuarios set pin_hash = null").execute(&b.dono).await.unwrap();
    assert_eq!(confere(1, r, json!({ "pin": "1111" })).await, (422, "sem_pin".into()));
}

/// Quem prende o PIN de novo sem acertar no meio espera cada vez mais. Só o acerto, ou o PIN novo, zera.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_espera_do_pin_cresce_ate_o_acerto(dono: PgPool) {
    let b = banca(dono).await;
    let r = Cargo::Recepcao;
    let eu = b.casas[0].pessoas[&r].id;
    let tenta = async |cargo: Cargo, pin: &str| {
        let (s, v) = b.pede(0, cargo, "POST", "/eu/conferir", Some(json!({ "pin": pin }))).await;
        (s.as_u16(), v["erro"]["mensagem"].as_str().unwrap_or_default().to_owned())
    };
    // O tempo passa e solta, sem ninguém ter acertado.
    let passa = async || {
        sqlx::query("update usuarios set pin_preso_ate = now() - interval '1 second' where id = $1 and pin_preso_ate is not null")
            .bind(eu)
            .execute(&b.dono)
            .await
            .unwrap();
    };
    // Os erros de uma volta, um em cada momento, e quanto a pessoa espera no fim dela.
    let volta = async |espera: &str| {
        for _ in 0..4 {
            assert_eq!(tenta(r, "0000").await, (422, "O PIN não confere.".into()));
            passa().await;
        }
        let fim = format!(
            "O PIN não confere. Foram cinco erros: espere {espera}, ou confirme na sua conta que é você e escolha outro."
        );
        assert_eq!(tenta(r, "0000").await, (422, fim));
        let preso = format!("Muitas tentativas. Espere {espera}.");
        assert_eq!(tenta(r, apoio::PIN).await, (429, preso), "nem o certo entra antes da hora");
        assert_eq!(tenta(Cargo::Financeiro, apoio::PIN).await.0, 204, "a colega segue");
        passa().await;
    };
    let ultima = "5 horas e 20 minutos";
    for espera in ["5 minutos", "20 minutos", "1 hora e 20 minutos", ultima, ultima, ultima] {
        volta(espera).await;
    }
    // Acertou: os erros de antes não contam mais, e três erros não prendem ninguém.
    assert_eq!(tenta(r, apoio::PIN).await.0, 204);
    for _ in 0..3 {
        assert_eq!(tenta(r, "0000").await.0, 422);
    }
    assert_eq!(tenta(r, apoio::PIN).await.0, 204);
    volta("5 minutos").await;

    // Preso, a saída é provar de outro jeito e escolher outro: vale na hora, e a conta recomeça. Só a senha não basta.
    volta("20 minutos").await;
    for _ in 0..5 {
        tenta(r, "0000").await;
    }
    assert_eq!(tenta(r, apoio::PIN).await.0, 429);
    let novo = json!({ "senha": "senha de antes", "pin": "8642" });
    let (_, v) = b.pede(0, r, "PUT", "/eu/pin", Some(novo.clone())).await;
    assert_eq!(codigo(&v), "falta_pin_antigo");
    sqlx::query("update sessoes set provada_em = now() where usuario_id = $1")
        .bind(eu)
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(b.pede(0, r, "PUT", "/eu/pin", Some(novo)).await.0, S::NO_CONTENT);
    assert_eq!(tenta(r, "8642").await.0, 204);
}

/// Esqueceu a senha: a gerência dá uma provisória, a pessoa cai de tudo e troca pela própria.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn gerencia_da_senha_provisoria(dono: PgPool) {
    let b = banca(dono).await;
    let r = &b.casas[0].pessoas[&Cargo::Recepcao];
    let rota = format!("/equipe/{}/senha", r.id);
    let com =
        |pin: &str, senha: &str, motivo: &str| Some(json!({ "pin": pin, "senha": senha, "motivo": motivo }));
    let bom = || com(apoio::PIN, "lagoa clara 82", "esqueceu a senha");
    let pede = async |casa: usize, c: Cargo, rota: &str, corpo: Option<Value>| {
        let (st, v) = b.pede(casa, c, "POST", rota, corpo).await;
        (st.as_u16(), codigo(&v).to_owned())
    };
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.1["senha_provisoria"], false);
    for c in [Cargo::Recepcao, Cargo::Profissional, Cargo::Enfermagem, Cargo::Financeiro] {
        assert_eq!(pede(0, c, &rota, bom()).await.0, 403);
    }
    assert_eq!(pede(1, Cargo::Gerencia, &rota, bom()).await.0, 404, "a vizinha não mexe aqui");
    let g = Cargo::Gerencia;
    assert_eq!(pede(0, g, &rota, com("0000", "lagoa clara 82", "esqueceu a senha")).await.1, "pin_errado");
    assert_eq!(pede(0, g, &rota, com(apoio::PIN, "lagoa clara 82", "oi")).await.1, "falta_motivo");
    assert_eq!(pede(0, g, &rota, com(apoio::PIN, "curta", "esqueceu a senha")).await.1, "senha_fraca");
    let minha = format!("/equipe/{}/senha", b.casas[0].pessoas[&g].id);
    assert_eq!(pede(0, g, &minha, bom()).await.1, "proprio_acesso");
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, S::OK, "nada disso derrubou ninguém");

    assert_eq!(pede(0, g, &rota, bom()).await.0, 204);
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, S::UNAUTHORIZED);
    let detalhe: Value =
        sqlx::query_scalar("select detalhe from auditoria where acao = 'deu_senha' and alvo_id = $1")
            .bind(r.id)
            .fetch_one(&b.dono)
            .await
            .unwrap();
    assert_eq!(detalhe, json!({ "motivo": "esqueceu a senha" }), "a senha nunca fica no histórico");
    // Entra com a provisória, ouve que precisa trocar, troca, e o aviso some.
    let (token, resumo) = novo_token().unwrap();
    sqlx::query("insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $2, $3, now() + interval '1 hour')")
        .bind(b.casas[0].id).bind(resumo.as_slice()).bind(r.id).execute(&b.dono).await.unwrap();
    let dela =
        async |m: &str, rota: &str, c: Option<Value>| b.pede_com("lumiar", Some(&token), m, rota, c).await;
    assert_eq!(dela("GET", "/eu", None).await.1["senha_provisoria"], true);
    // O servidor recusa o resto, de leitura e de escrita, até ela escolher a própria. Errar a troca não abre nada.
    let ruim = json!({ "atual": "lagoa clara 82", "nova": "lagoa clara 82" });
    assert_eq!(codigo(&dela("PUT", "/eu/senha", Some(ruim)).await.1), "senha_igual");
    for (m, rota, c) in [
        ("GET", "/modulos", None),
        ("GET", "/eu/aparelhos", None),
        ("PUT", "/eu/pin", Some(json!({ "senha": "lagoa clara 82", "pin": "8642" }))),
        ("POST", "/eu/conferir", Some(json!({ "pin": apoio::PIN }))),
        ("POST", "/eu/fator", Some(json!({ "senha": "lagoa clara 82" }))),
    ] {
        let (st, v) = dela(m, rota, c).await;
        assert_eq!((st, codigo(&v)), (S::FORBIDDEN, "troque_a_senha"), "{m} {rota}");
    }
    assert_eq!(
        b.pede(1, Cargo::Recepcao, "GET", "/eu/aparelhos", None).await.0,
        S::OK,
        "a vizinha não tem nada com isso"
    );
    let troca = json!({ "atual": "lagoa clara 82", "nova": "a minha de verdade" });
    assert_eq!(dela("PUT", "/eu/senha", Some(troca)).await.0, S::NO_CONTENT);
    assert_eq!(dela("GET", "/eu", None).await.1["senha_provisoria"], false);
    assert_eq!(dela("GET", "/eu/aparelhos", None).await.0, S::OK);
    assert_eq!(pede(0, g, &rota, bom()).await.0, 204);
    let resumo = novo_token().unwrap();
    sqlx::query("insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $2, $3, now() + interval '1 hour')")
        .bind(b.casas[0].id).bind(resumo.1.as_slice()).bind(r.id).execute(&b.dono).await.unwrap();
    assert_eq!(
        b.pede_com("lumiar", Some(&resumo.0), "POST", "/sair", None).await.0,
        S::NO_CONTENT,
        "sair sempre pode"
    );

    // Quem cuida da equipe sem ser gerência não toma o acesso de quem manda.
    let f = b.casas[0].pessoas[&Cargo::Financeiro].id;
    sqlx::query("update usuarios set permissoes_mais = $2 where id = $1")
        .bind(f)
        .bind(1_i64 << (nucleo::Permissao::GerenciarUsuarios as u32))
        .execute(&b.dono)
        .await
        .unwrap();
    b.app.esquece_pessoa(b.casas[0].id, f).await;
    assert_eq!(pede(0, Cargo::Financeiro, &minha, bom()).await.0, 403);
    // Nem de quem pode mais do que ela. De quem pode o mesmo, troca.
    let medica = format!("/equipe/{}/senha", b.casas[0].pessoas[&Cargo::Profissional].id);
    assert_eq!(pede(0, Cargo::Financeiro, &medica, bom()).await.0, 403);
    assert_eq!(pede(0, Cargo::Financeiro, &rota, bom()).await.0, 403);
    sqlx::query("update usuarios set permissoes_mais = permissoes_mais | $2 where id = $1")
        .bind(f)
        .bind(Cargo::Recepcao.padrao().0)
        .execute(&b.dono)
        .await
        .unwrap();
    b.app.esquece_pessoa(b.casas[0].id, f).await;
    assert_eq!(pede(0, Cargo::Financeiro, &rota, bom()).await.0, 204);
}

/// A pessoa vê onde está dentro e fecha o que esqueceu aberto. Só o dela.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn meus_aparelhos(dono: PgPool) {
    let b = banca(dono).await;
    let casa = &b.casas[0];
    let r = Cargo::Recepcao;
    let mut outras = Vec::new();
    for _ in 0..2 {
        let (t, resumo) = novo_token().unwrap();
        sqlx::query("insert into sessoes (clinica_id, token_hash, usuario_id, expira_em, agente) values ($1, $2, $3, now() + interval '1 hour', 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Safari/604.1')")
            .bind(casa.id).bind(resumo.as_slice()).bind(casa.pessoas[&r].id).execute(&b.dono).await.unwrap();
        outras.push(t);
    }
    let lista = async |c: Cargo| b.pede(0, c, "GET", "/eu/aparelhos", None).await.1;
    let l = lista(r).await;
    let telas = l["telas"].as_array().unwrap();
    assert_eq!(
        (telas.len(), &telas[0]["esta"], &telas[1]["esta"], &l["confiaveis"]),
        (3, &json!(true), &json!(false), &json!([])),
        "{l}"
    );
    assert!(telas[1]["aparelho"]["nome"].is_string());
    let fecha = async |casa: usize, c: Cargo, corpo: Value| {
        b.pede(casa, c, "POST", "/eu/aparelhos/encerrar", Some(corpo)).await
    };
    // Nem a colega, nem a vizinha, nem a tela em que se está.
    let uma = json!({ "id": telas[1]["id"] });
    assert_eq!(fecha(0, Cargo::Gerencia, uma.clone()).await.0, S::NOT_FOUND);
    assert_eq!(fecha(1, r, uma.clone()).await.0, S::NOT_FOUND);
    assert_eq!(fecha(0, r, json!({ "id": telas[0]["id"] })).await.0, S::NOT_FOUND);
    assert_eq!(fecha(0, r, uma).await, (S::OK, json!({ "encerradas": 1 })));
    assert_eq!(fecha(0, r, json!({})).await, (S::OK, json!({ "encerradas": 1 })));
    for t in &outras {
        assert_eq!(b.pede_com("lumiar", Some(t), "GET", "/eu", None).await.0, S::UNAUTHORIZED);
    }
    assert_eq!(b.pede(0, r, "GET", "/eu", None).await.0, S::OK);
    assert_eq!(lista(r).await["telas"].as_array().unwrap().len(), 1);
    assert_eq!(lista(Cargo::Gerencia).await["telas"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn eu_diz_o_que_falta_para_assinar(dono: PgPool) {
    let b = banca(dono).await;
    let falta = async |c: Cargo| {
        let u = b.pede(0, c, "GET", "/eu", None).await.1["usuario"].clone();
        (u["tem_pin"].clone(), u["tem_conselho"].clone())
    };
    assert_eq!(falta(Cargo::Recepcao).await, (json!(true), Value::Null), "quem não atende não tem conselho");
    // Foi convidada para atender e ainda não tem ficha: é o registro que falta. Com a ficha desligada, não se pede nada.
    let convidada = b.casas[0].pessoas[&Cargo::Enfermagem].id;
    assert_eq!(falta(Cargo::Enfermagem).await.1, Value::Null, "a enfermagem trabalha sem agenda");
    sqlx::query("update usuarios set cargo = 'Profissional' where id = $1")
        .bind(convidada)
        .execute(&b.dono)
        .await
        .unwrap();
    b.app.esquece_pessoa(b.casas[0].id, convidada).await;
    assert_eq!(falta(Cargo::Enfermagem).await.1, json!(false));
    let de_quem = async || {
        let l = b.pede(0, Cargo::Gerencia, "GET", "/equipe", None).await.1;
        l["itens"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["falta_registro"] == true)
            .map(|p| p["id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(de_quem().await, [json!(convidada)], "quem convidou também vê");
    sqlx::query("insert into profissionais (clinica_id, id, usuario_id, nome, curto, ativo) values ($1, gen_random_uuid(), $2, 'Dra. Sônia', 'Dra. Sônia', false)")
        .bind(b.casas[0].id)
        .bind(convidada)
        .execute(&b.dono)
        .await
        .unwrap();
    assert!(de_quem().await.is_empty());
    sqlx::query("delete from profissionais where usuario_id = $1")
        .bind(convidada)
        .execute(&b.dono)
        .await
        .unwrap();
    sqlx::query("update profissionais set conselho = null").execute(&b.dono).await.unwrap();
    sqlx::query("update usuarios set pin_hash = null").execute(&b.dono).await.unwrap();
    assert_eq!(falta(Cargo::Profissional).await, (json!(false), json!(false)));
    sqlx::query("update profissionais set conselho = 'CRM 123456 SP'").execute(&b.dono).await.unwrap();
    assert_eq!(falta(Cargo::Profissional).await.1, json!(true));
    // Profissão sem conselho próprio assina com o nome: não há o que avisar.
    sqlx::query("update profissionais set conselho = null").execute(&b.dono).await.unwrap();
    sqlx::query("insert into clinica_areas (clinica_id, areas) values ($1, '{podologia}')")
        .bind(b.casas[0].id)
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(falta(Cargo::Profissional).await.1, Value::Null);
    assert_eq!(falta(Cargo::Enfermagem).await.1, Value::Null);
}

/// O sistema se monta pela profissão de quem entrou, dentro do que a Silvea deu à clínica.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn eu_digo_a_minha_area(dono: PgPool) {
    let b = banca(dono).await;
    let area = async |casa: usize, c: Cargo| {
        let (st, v) = b.pede(casa, c, "GET", "/eu", None).await;
        assert_eq!(st, S::OK, "{v}");
        (v["area"].as_str().unwrap().to_owned(), v["areas"].clone())
    };
    let conselho = async |c: &str| {
        sqlx::query("update profissionais set conselho = $1").bind(c).execute(&b.dono).await.unwrap();
    };
    let tem = async |casa: usize, areas: &[&str]| {
        sqlx::query(
            "insert into clinica_areas (clinica_id, areas) values ($1, $2) on conflict (clinica_id) do update set areas = $2",
        )
        .bind(b.casas[casa].id)
        .bind(areas)
        .execute(&b.dono)
        .await
        .unwrap();
    };
    let (prof, recepcao) = (Cargo::Profissional, Cargo::Recepcao);
    // Clínica antiga, sem escolha: nada muda, nem com a ferramenta de outra área ligada.
    conselho("CRN 1234 SP").await;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) select id, 'nutricao', 'ligado' from clinicas")
        .execute(&b.dono)
        .await
        .unwrap();
    assert_eq!(area(0, prof).await, ("medica".into(), json!(["medica"])));
    assert_eq!(b.pede(0, prof, "GET", "/eu", None).await.1["jeito"], "equipe");

    tem(0, &["medica", "nutricao"]).await;
    assert_eq!(area(0, prof).await, ("nutricao".into(), json!(["medica", "nutricao"])));
    assert_eq!(area(0, recepcao).await.0, "medica", "quem não atende vê a principal");
    assert_eq!(area(1, prof).await, ("medica".into(), json!(["medica"])), "a vizinha não muda");

    // A técnica da veterinária vê a veterinária, e a gerência diz a de quem tem duas.
    tem(1, &["veterinaria"]).await;
    conselho("COREN 777 SP").await;
    assert_eq!(area(1, prof).await.0, "veterinaria");
    tem(0, &["fisioterapia", "terapia_ocupacional"]).await;
    conselho("CREFITO 3").await;
    assert_eq!(area(0, prof).await.0, "fisioterapia");
    sqlx::query("update profissionais set area = 'terapia_ocupacional'").execute(&b.dono).await.unwrap();
    assert_eq!(area(0, prof).await.0, "terapia_ocupacional");
    assert_eq!(
        area(1, prof).await.0,
        "veterinaria",
        "o que a gerência disse não abre o que a clínica não tem"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_clinica_diz_o_que_perguntar_a_quem_chega(dono: PgPool) {
    let b = banca(dono).await;
    let chave = async |casa: &str| {
        let (st, v) = b.pede_com(casa, None, "GET", "/clinica", None).await;
        assert_eq!((st, &v["slug"]), (S::OK, &json!(casa)), "{v}");
        v["chave"].as_str().unwrap().to_owned()
    };
    assert_eq!(chave("lumiar").await, "nascimento", "quem nunca escolheu área");
    for (areas, certo) in [
        (["veterinaria"].as_slice(), "telefone"),
        (&["medica", "veterinaria"], "as_duas"),
        (&["medica", "nutricao"], "nascimento"),
    ] {
        sqlx::query(
            "insert into clinica_areas (clinica_id, areas) values ($1, $2) on conflict (clinica_id) do update set areas = $2",
        )
        .bind(b.casas[0].id)
        .bind(areas)
        .execute(&b.dono)
        .await
        .unwrap();
        assert_eq!(chave("lumiar").await, certo);
        assert_eq!(chave("aroeira").await, "nascimento", "a vizinha não muda junto");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_prazo_do_teste_e_de_quem_cuida_do_sistema(dono: PgPool) {
    let b = banca(dono).await;
    sqlx::query(
        "insert into contratos (clinica_id, plano_id, situacao, passo, responsavel, teste_ate, nasceu_em_teste) \
         select id, 'essencial', 'implantacao', 1, 'Sofia Lins', (now() at time zone 'America/Sao_Paulo')::date + 3, true from clinicas",
    )
    .execute(&b.dono)
    .await
    .unwrap();
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.1["teste"], Value::Null);
    assert_eq!(b.pede(0, Cargo::Recepcao, "POST", "/teste/visto", None).await.0, S::FORBIDDEN);
    let t = b.pede(0, Cargo::Gerencia, "GET", "/eu", None).await.1["teste"].clone();
    assert_eq!((&t["dias"], &t["perto"], &t["avisada"]), (&json!(3), &json!(true), &json!(false)));
    assert_eq!(b.pede(0, Cargo::Gerencia, "POST", "/teste/visto", None).await.0, S::NO_CONTENT);
    assert_eq!(b.pede(0, Cargo::Gerencia, "GET", "/eu", None).await.1["teste"]["avisada"], true);
    // A vizinha não foi avisada por tabela.
    assert_eq!(b.pede(1, Cargo::Gerencia, "GET", "/eu", None).await.1["teste"]["avisada"], false);
}
