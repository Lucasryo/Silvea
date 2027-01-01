//! O que se abre sem chave: o calendário, o botão e a página de marcar. E a central, que junta tudo.

use axum::http::StatusCode as S;
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{Mesa, TUDO};

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_calendario_diz_so_ocupado_ou_as_iniciais(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let a = m.marca(2, 9).await;
    let b = m.marca(2, 11).await;
    m.anda(&b, "cancelado").await;
    let cria = |quem: Value, mostra: &str| json!({ "profissional_id": quem, "mostra": mostra });
    let caminho = |v: &Value| {
        let e = v["endereco"].as_str().unwrap();
        e[e.find("/calendario/").unwrap()..].to_owned()
    };
    let ocupado =
        m.gerencia("POST", "/ligacoes/calendarios", cria(json!(m.b.casas[0].profissional), "ocupado")).await;
    let todos = m.gerencia("POST", "/ligacoes/calendarios", cria(Value::Null, "iniciais")).await;
    let (st, h, t) = m.cru("lumiar", "GET", &caminho(&ocupado), vec![], &[]).await;
    let t = String::from_utf8(t).unwrap();
    assert_eq!((st, h["content-type"].to_str().unwrap()), (S::OK, "text/calendar; charset=utf-8"));
    assert_eq!(t.matches("BEGIN:VEVENT").count(), 1, "{t}");
    assert!(
        t.contains("SUMMARY:Ocupado\r\n") && t.contains(&format!("UID:{}@silvea", a["id"].as_str().unwrap())),
        "{t}"
    );
    assert!(t.starts_with("BEGIN:VCALENDAR\r\n") && t.ends_with("END:VCALENDAR\r\n"));
    let t2 = String::from_utf8(m.cru("lumiar", "GET", &caminho(&todos), vec![], &[]).await.2).unwrap();
    assert!(t2.contains("SUMMARY:N. C.\\, Dra. Marina\r\n"), "{t2}");
    for t in [&t, &t2] {
        assert!(
            !t.contains("Nair")
                && !t.contains("Coelho")
                && !t.contains("segredo")
                && !t.contains("90000-0001")
                && !t.contains("900000001"),
            "{t}"
        );
    }
    assert_eq!(
        m.num("select sum(certas)::bigint from ligacoes_contas where ligacao = 'calendario'").await,
        2
    );
    assert_eq!(m.num("select count(*) from ligacoes_calendarios where lido_em is not null").await, 2);

    // O endereço só abre na própria clínica, some quando apagam e nunca mais aparece na lista.
    assert_eq!(m.cru("aroeira", "GET", &caminho(&ocupado), vec![], &[]).await.0, S::NOT_FOUND);
    let lista = m.gerencia("GET", "/ligacoes/calendarios", Value::Null).await.to_string();
    let segredo = caminho(&ocupado).replace("/calendario/", "").replace(".ics", "");
    assert!(!lista.contains(&segredo) && lista.contains("Dra. Marina Falcão"));
    let rota = format!("/ligacoes/calendarios/{}", ocupado["id"].as_str().unwrap());
    assert_eq!(m.b.pede(1, Cargo::Gerencia, "DELETE", &rota, None).await.0, S::NOT_FOUND);
    assert_eq!(m.b.pede(0, Cargo::Recepcao, "DELETE", &rota, None).await.0, S::FORBIDDEN);
    let alheio =
        m.b.pede(
            0,
            Cargo::Gerencia,
            "POST",
            "/ligacoes/calendarios",
            Some(cria(json!(m.b.casas[1].profissional), "ocupado")),
        )
        .await;
    assert_eq!(alheio.0, S::NOT_FOUND, "{}", alheio.1);
    // Quem criou saiu da clínica: o endereço para de abrir.
    let sofia = m.b.casas[0].pessoas[&Cargo::Gerencia].id;
    let ativo = async |sim: bool| {
        sqlx::query("update usuarios set ativo = $2 where id = $1")
            .bind(sofia)
            .bind(sim)
            .execute(&m.b.dono)
            .await
            .unwrap();
    };
    ativo(false).await;
    assert_eq!(m.cru("lumiar", "GET", &caminho(&ocupado), vec![], &[]).await.0, S::NOT_FOUND);
    ativo(true).await;
    assert_eq!(m.cru("lumiar", "GET", &caminho(&ocupado), vec![], &[]).await.0, S::OK);

    m.gerencia("DELETE", &rota, Value::Null).await;
    assert_eq!(m.cru("lumiar", "GET", &caminho(&ocupado), vec![], &[]).await.0, S::NOT_FOUND);
    m.modulo("api", "desligado").await;
    assert_eq!(m.cru("lumiar", "GET", &caminho(&todos), vec![], &[]).await.0, S::NOT_FOUND);
    assert_eq!(m.b.pede(0, Cargo::Gerencia, "GET", "/ligacoes/calendarios", None).await.0, S::FORBIDDEN);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_vem_do_site_ganha_ficha_nova_e_o_link(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let v = m.gerencia("GET", "/ligacoes/botao", Value::Null).await;
    assert!(v["codigo"].as_str().unwrap().contains("/botao.js"), "{v}");
    let (st, h, js) = m.cru("lumiar", "GET", "/botao.js", vec![], &[]).await;
    assert_eq!((st, h["cross-origin-resource-policy"].to_str().unwrap()), (S::OK, "cross-origin"));
    let js = String::from_utf8(js).unwrap();
    for rastro in ["fetch", "cookie", "localStorage", "XMLHttp", "sendBeacon", "http://", "https://"] {
        assert!(!js.contains(rastro), "{rastro}");
    }
    let (st, _, html) = m.cru("lumiar", "GET", "/marcar", vec![], &[]).await;
    assert_eq!(st, S::OK);
    assert!(!String::from_utf8(html).unwrap().contains("<script"));

    // O nome e o telefone são os da Nair, que já é paciente. A página não conta, e nem usa a ficha dela.
    let manda = |t: &'static str| {
        m.cru(
            "lumiar",
            "POST",
            "/marcar",
            t.as_bytes().to_vec(),
            &[("content-type", "application/x-www-form-urlencoded")],
        )
    };
    let nair = "nome=Nair+Coelho&telefone=%2811%29+90000-0001&nascimento=1968-03-02&site=";
    let (st, h, _) = manda(nair).await;
    let vai = h["location"].to_str().unwrap().to_owned();
    assert_eq!((st, vai.starts_with("/p#")), (S::SEE_OTHER, true));
    assert_eq!(m.num("select count(*) from pacientes where nome = 'Nair Coelho' and clinica_id = (select id from clinicas where slug = 'lumiar')").await, 2);
    let resumo = nucleo::sessao::resume(vai.strip_prefix("/p#").unwrap());
    let (assunto, da_nova): (String, bool) = sqlx::query_as(
        "select l.assunto, l.paciente_id <> $2 and l.assunto_id = l.paciente_id from links l where l.token_hash = $1 and l.expira_em < now() + interval '3 hours'",
    )
    .bind(resumo.as_slice())
    .bind(m.b.casas[0].paciente)
    .fetch_one(&m.b.dono)
    .await
    .unwrap();
    assert_eq!((assunto.as_str(), da_nova), ("agendar", true));
    // De novo com os mesmos dados: a mesma ficha, e o link de antes deixa de valer.
    assert_eq!(manda(nair).await.0, S::SEE_OTHER);
    assert_eq!(m.num("select count(*) from pacientes where nome = 'Nair Coelho' and clinica_id = (select id from clinicas where slug = 'lumiar')").await, 2);
    assert_eq!(
        m.num("select count(*) from links where assunto = 'agendar' and encerrado_em is null").await,
        1
    );

    for ruim in [
        "nome=Rosa&telefone=123&nascimento=1990-01-01",
        "nome=Rosa&telefone=11988880007&nascimento=",
        "",
        "nome=Rosa&telefone=11988880007&nascimento=1990-01-01&site=http",
    ] {
        let (st, _, b) = manda(ruim).await;
        assert_eq!(st, S::UNPROCESSABLE_ENTITY, "{ruim}");
        assert!(String::from_utf8(b).unwrap().contains("role=\"alert\""));
    }
    let (_, _, b) = manda("nome=%3Cscript%3Ealert(1)%3C%2Fscript%3E&telefone=1&nascimento=1990-01-01").await;
    assert!(!String::from_utf8(b).unwrap().contains("<script"));

    // Desfazer pela equipe tira a ficha que o site criou.
    let passo: uuid::Uuid =
        sqlx::query_scalar("select id from passos where acao like '%criou_pelo_site' order by id limit 1")
            .fetch_one(&m.b.dono)
            .await
            .unwrap();
    let previa = m.b.pede(0, Cargo::Gerencia, "GET", &format!("/passos/{passo}/desfazer"), None).await;
    assert_eq!(previa.0, S::OK, "{}", previa.1);

    m.faz("insert into auditoria (clinica_id, id, acao, alvo) select id, id_em_ordem(), 'criou_pelo_site', 'paciente' from clinicas, generate_series(1, 60) where slug = 'lumiar'").await;
    let (st, _, b) = manda("nome=Rosa+Lima&telefone=11977770001&nascimento=1990-01-01&site=").await;
    let novo = String::from_utf8(b).unwrap();
    assert_eq!((st, novo.contains("Muita gente")), (S::UNPROCESSABLE_ENTITY, true));
    // Quem já é paciente ouve a mesma frase, letra por letra: a página não conta quem se trata ali. Mas a recepção recebe o
    // pedido, uma vez só.
    let conhecida = "nome=NAIR+COELHO&telefone=11900000077&nascimento=1968-03-14&site=";
    m.faz("update pacientes set telefone = '(11) 90000-0077', nascimento = '1968-03-14' where nome = 'Nair Coelho' and id not in (select alvo_id from auditoria where acao = 'criou_pelo_site' and alvo_id is not null)").await;
    for _ in 0..2 {
        let (st, _, b) = manda(conhecida).await;
        let dela = String::from_utf8(b).unwrap();
        assert!(dela.contains("role=\"alert\""), "{st} {dela}");
        let recado =
            |t: &str| t.split("role=\"alert\">").nth(1).unwrap().split("</p>").next().unwrap().to_owned();
        assert_eq!((st, recado(&dela)), (S::UNPROCESSABLE_ENTITY, recado(&novo)));
    }
    assert_eq!(m.num("select count(*) from tarefas where para_cargo = 'Recepcao' and texto like 'Quis marcar pelo site%'").await, 1);

    m.modulo("agendamento_online", "desligado").await;
    assert_eq!(m.cru("lumiar", "GET", "/marcar", vec![], &[]).await.0, S::NOT_FOUND);
    assert_eq!(manda(nair).await.0, S::NOT_FOUND);
    assert_eq!(m.b.pede(0, Cargo::Gerencia, "GET", "/ligacoes/botao", None).await.0, S::FORBIDDEN);
}

/// O limite de uma rede não fecha a página para as outras: um programa insistindo de um lugar não tira a vez de ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uma_rede_insistindo_nao_fecha_a_pagina_das_outras(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let manda = async |rede: &str, n: usize| {
        let corpo = format!("nome=Pessoa+Exemplo+{n}&telefone=119{n:08}&nascimento=1990-01-01&site=");
        let h = [("content-type", "application/x-www-form-urlencoded"), ("x-real-ip", rede)];
        m.cru("lumiar", "POST", "/marcar", corpo.into_bytes(), &h).await.0
    };
    for n in 0..10 {
        assert_eq!(manda("203.0.113.7", n).await, S::SEE_OTHER, "{n}");
    }
    assert_eq!(manda("203.0.113.7", 10).await, S::UNPROCESSABLE_ENTITY);
    // Quem já tinha começado continua, e a rede ao lado nem percebe.
    assert_eq!(manda("203.0.113.7", 3).await, S::SEE_OTHER);
    assert_eq!(manda("203.0.113.8", 11).await, S::SEE_OTHER);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_central_mostra_o_que_ha_e_o_que_passou(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let estados = |v: &Value| -> std::collections::BTreeMap<String, String> {
        v["itens"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| (l["id"].as_str().unwrap().into(), l["estado"].as_str().unwrap().into()))
            .collect()
    };
    let e = estados(&m.gerencia("GET", "/ligacoes", Value::Null).await);
    assert_eq!(e.len(), 10);
    for (id, estado) in [
        ("chaves", "desligada"),
        ("botao_no_site", "ligada"),
        ("banco", "desligada"),
        ("tiss", "espera_contrato"),
        ("laboratorio", "espera_contrato"),
    ] {
        assert_eq!(e[id], estado, "{id}");
    }
    for (id, codigo) in
        [("tiss", "espera_contrato"), ("banco", "tem_tela_propria"), ("calendario", "tem_tela_propria")]
    {
        let r =
            m.b.pede(
                0,
                Cargo::Gerencia,
                "PUT",
                &format!("/ligacoes/{id}"),
                Some(json!({ "versao": 0, "campos": {}, "pin": apoio::PIN })),
            )
            .await;
        assert_eq!((r.0, &r.1["erro"]["codigo"]), (S::CONFLICT, &json!(codigo)));
    }
    let k = m.chave(0, &TUDO).await;
    m.fora("lumiar", &k, "GET", "/aberta/tipos", Value::Null, &[]).await;
    m.fora("lumiar", &k, "GET", "/aberta/agenda", Value::Null, &[]).await;
    m.fora("lumiar", &k, "POST", "/aberta/pacientes", json!({ "nome": "Caio Prado" }), &[]).await;
    let v = m.gerencia("GET", "/ligacoes", Value::Null).await;
    let chaves = v["itens"].as_array().unwrap().iter().find(|l| l["id"] == "chaves").unwrap().clone();
    assert_eq!((&chaves["saude"]["certas"], &chaves["saude"]["erradas"]), (&json!(2), &json!(1)), "{chaves}");
    let r = m.gerencia("GET", "/ligacoes/registro?ligacao=chaves", Value::Null).await;
    let l = r["itens"].as_array().unwrap();
    assert_eq!(
        (l.len(), &l[0]["o_que"], &l[0]["situacao"], &l[1]["status"]),
        (2, &json!("Paciente criado"), &json!("certa"), &json!(422)),
        "{r}"
    );
    assert!(!r.to_string().contains("Caio"));
    for (q, st) in [("ligacao=nada", S::NOT_FOUND), ("situacao=outra", S::UNPROCESSABLE_ENTITY)] {
        assert_eq!(m.b.pede(0, Cargo::Gerencia, "GET", &format!("/ligacoes/registro?{q}"), None).await.0, st);
    }
    for rota in
        ["/ligacoes", "/ligacoes/registro", "/ligacoes/botao", "/ligacoes/chaves", "/ligacoes/calendarios"]
    {
        assert_eq!(m.b.pede(0, Cargo::Recepcao, "GET", rota, None).await.0, S::FORBIDDEN, "{rota}");
    }
    // A vizinha não vê nada disto, e o painel da Silvea vê a conta sem ver o que passou.
    assert_eq!(
        estados(&m.b.pede(1, Cargo::Gerencia, "GET", "/ligacoes", None).await.1)["chaves"],
        "desligada"
    );
    let mut tx = m.b.dono.begin().await.unwrap();
    sqlx::query("set local role silvea_plataforma").execute(&mut *tx).await.unwrap();
    let (certas, erradas): (i64, i64) =
        sqlx::query_as("select certas, erradas from ligacoes_em_uso where ligacao = 'chaves'")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    assert_eq!((certas, erradas), (2, 1));
    assert!(sqlx::query("select dados from ligacoes_entregas").execute(&mut *tx).await.is_err());
}
