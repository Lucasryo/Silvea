#![allow(clippy::unwrap_used)]
use apoio::{Banca, codigo_de};
use axum::http::{HeaderMap, StatusCode as S, header};
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;

const SENHA: &str = "frase de teste da plataforma";

/// As rotas daqui junto com as de quem entra na clínica, para provar que uma sessão não vale na outra.
async fn banca(dono: PgPool) -> Banca {
    let hash = nucleo::senha::embaralha(SENHA.into()).await.unwrap();
    sqlx::query("insert into plataforma_usuarios (id, nome, email, senha_hash) values ($1, 'Sofia Lins', 'sofia@silvea.exemplo', $2)")
        .bind(novo_id()).bind(hash).execute(&dono).await.unwrap();
    Banca::nova_com(dono, |app| {
        plataforma::rotas(&app)
            .merge(identidade::rotas())
            .merge(identidade::rota_de_entrar())
            .layer(axum::middleware::from_fn_with_state(app.clone(), plataforma::separa))
            .with_state(app)
    })
    .await
}
async fn senha_certa(b: &Banca) -> Value {
    let c = json!({ "email": " Sofia@silvea.exemplo", "senha": SENHA });
    let (st, h, r) = b.pede_cru("painel", None, "POST", "/plataforma/entrar", Some(c)).await;
    assert_eq!(st, S::OK, "{r}");
    assert!(!h.contains_key(header::SET_COOKIE), "só a senha não abre nada");
    r
}
async fn com_codigo(b: &Banca, passe: &Value, codigo: &str) -> (S, HeaderMap, Value) {
    let c = json!({ "passe": passe, "codigo": codigo });
    b.pede_cru("painel", None, "POST", "/plataforma/entrar/codigo", Some(c)).await
}
/// Senha, liga o segundo fator, código.
async fn liga(b: &Banca) -> (String, Value, Value) {
    let r = senha_certa(b).await;
    assert_eq!(r["falta"], "ligar");
    let (st, _, l) = b
        .pede_cru("painel", None, "POST", "/plataforma/entrar/ligar", Some(json!({ "passe": r["passe"] })))
        .await;
    assert_eq!(st, S::OK, "{l}");
    let (st, h, e) = com_codigo(b, &r["passe"], &codigo_de(&l["segredo"], 0)).await;
    assert_eq!(st, S::OK, "{e}");
    let c = h[header::SET_COOKIE].to_str().unwrap();
    assert!(
        c.starts_with("silvea_plataforma=") && c.contains("HttpOnly") && c.contains("SameSite=Strict"),
        "{c}"
    );
    (c.split(';').next().unwrap().to_owned(), e, l["segredo"].clone())
}
async fn entra(b: &Banca) -> String {
    liga(b).await.0
}
fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}
fn nova(slug: &str) -> Value {
    json!({ "id": novo_id(), "nome": "Ipê Fisioterapia", "slug": slug, "plano": "essencial", "area": "Fisioterapia",
        "responsavel": "Lia Fontes", "email": "lia@ipe.exemplo" })
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cria_clinica_e_a_gerencia_entra(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let pede = async |metodo: &str, rota: &str, corpo: Option<Value>| {
        let (st, _, v) = b.pede_cru("painel", Some(&c), metodo, rota, corpo).await;
        (st, v)
    };
    assert_eq!(pede("GET", "/plataforma/eu", None).await.1["nome"], "Sofia Lins");
    // Alguém já procurou este endereço: a memória guardou que não existe.
    assert_eq!(b.pede_com("ipe", None, "GET", "/clinica", None).await.0, S::NOT_FOUND);
    let n = nova("ipe");
    let (st, r) = pede("POST", "/plataforma/clinicas", Some(n.clone())).await;
    assert_eq!(
        (st, &r["situacao"], &r["endereco"], &r["usuarios"]),
        (S::CREATED, &json!("implantacao"), &json!("ipe.localhost"), &json!(1)),
        "{r}"
    );
    let primeira = r["senha_inicial"].as_str().unwrap().to_owned();
    assert_eq!(primeira.len(), 19);
    // A resposta se perdeu e a tela repetiu: vale a senha nova, sem outra clínica.
    let r = pede("POST", "/plataforma/clinicas", Some(n.clone())).await.1;
    let senha = r["senha_inicial"].as_str().unwrap().to_owned();
    let login = |s: &str| Some(json!({ "email": "lia@ipe.exemplo", "senha": s }));
    assert_eq!(b.pede_com("ipe", None, "POST", "/entrar", login(&primeira)).await.0, S::UNPROCESSABLE_ENTITY);
    assert_eq!(b.pede_com("ipe", None, "POST", "/entrar", login(&senha)).await.0, S::NO_CONTENT);
    // Depois que alguém entrou, a plataforma não mexe mais na senha de ninguém.
    let r = pede("POST", "/plataforma/clinicas", Some(n)).await.1;
    assert_eq!(r["senha_inicial"], Value::Null);
    assert_eq!(b.pede_com("ipe", None, "POST", "/entrar", login(&senha)).await.0, S::NO_CONTENT);

    for (slug, st, cod) in [
        ("ipe", S::CONFLICT, "slug_repetido"),
        ("painel", S::UNPROCESSABLE_ENTITY, "slug_reservado"),
        ("www", S::UNPROCESSABLE_ENTITY, "slug_reservado"),
        ("Ip ê", S::UNPROCESSABLE_ENTITY, "slug_invalido"),
    ] {
        let r = pede("POST", "/plataforma/clinicas", Some(nova(slug))).await;
        assert_eq!((r.0, codigo(&r.1)), (st, cod), "{slug}");
    }
    let mut x = nova("outra");
    x["plano"] = json!("ouro");
    assert_eq!(codigo(&pede("POST", "/plataforma/clinicas", Some(x)).await.1), "plano_desconhecido");
    assert_eq!(
        b.pede_com("outra", None, "GET", "/clinica", None).await.0,
        S::NOT_FOUND,
        "nada ficou pela metade"
    );

    let l = pede("GET", "/plataforma/clinicas?busca=IPE", None).await.1;
    assert_eq!((l["itens"].as_array().unwrap().len(), &l["somas"]["implantacao"]), (1, &json!(1)), "{l}");
    assert!(
        l["itens"][0]["modulos"].as_array().unwrap().contains(&json!("estoque"))
            && l["itens"][0]["usada_em"].is_string()
    );
    assert_eq!(pede("GET", "/plataforma/clinicas?situacao=ativa", None).await.1["itens"], json!([]));
    assert_eq!(pede("GET", "/plataforma/planos", None).await.1["itens"].as_array().unwrap().len(), 3);
    let h = pede("GET", "/plataforma/historico", None).await.1;
    let acoes: Vec<&str> =
        h["itens"].as_array().unwrap().iter().map(|h| h["acao"].as_str().unwrap()).collect();
    assert_eq!(acoes, ["trocou_senha_inicial", "criou_clinica", "entrou", "ligou_fator"]);
    assert!(!h.to_string().contains(&senha));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn suspender_deixa_ler_e_nunca_apaga(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let id = b.casas[0].id;
    sqlx::query("insert into contratos (clinica_id, plano_id, situacao, responsavel) select id, 'clinica', 'ativa', 'Sofia Lins' from clinicas")
        .execute(&b.dono).await.unwrap();
    let muda = async |v: Value| {
        let (st, _, r) =
            b.pede_cru("painel", Some(&c), "PATCH", &format!("/plataforma/clinicas/{id}"), Some(v)).await;
        (st, r)
    };
    let nada = Some(json!({ "versao": 1 }));
    let g = Cargo::Gerencia;
    let escreve =
        async |casa| b.pede(casa, g, "PATCH", &format!("/equipe/{}", novo_id()), nada.clone()).await;
    assert_ne!(codigo(&escreve(0).await.1), "clinica_suspensa");
    assert_eq!(codigo(&muda(json!({ "versao": 1, "situacao": "suspensa" })).await.1), "falta_aviso");
    let para = json!({ "versao": 1, "situacao": "suspensa", "aviso": "Falta o pagamento de novembro." });
    let (st, r) = muda(para.clone()).await;
    assert_eq!((st, &r["situacao"], &r["versao"]), (S::OK, &json!("suspensa"), &json!(2)), "{r}");
    assert_eq!(codigo(&muda(para).await.1), "versao_antiga");
    // Vale no pedido seguinte, sem esperar a memória vencer.
    assert_eq!(codigo(&escreve(0).await.1), "clinica_suspensa");
    assert_ne!(codigo(&escreve(1).await.1), "clinica_suspensa");
    for rota in ["/eu", "/equipe", "/auditoria", "/acessos/fator"] {
        assert_eq!(b.pede(0, g, "GET", rota, None).await.0, S::OK, "{rota}");
    }
    let r = muda(json!({ "versao": 2, "situacao": "ativa" })).await.1;
    assert_eq!((&r["situacao"], &r["aviso"]), (&json!("ativa"), &Value::Null));
    assert_ne!(codigo(&escreve(0).await.1), "clinica_suspensa");
    let n: i64 = sqlx::query_scalar("select count(*) from pacientes").fetch_one(&b.dono).await.unwrap();
    assert_eq!(n, 2);
    for v in [
        json!({ "versao": 3, "situacao": "apagada" }),
        json!({ "versao": 3, "passo": 9 }),
        json!({ "versao": 3, "plano": "x" }),
    ] {
        assert_eq!(muda(v).await.0, S::UNPROCESSABLE_ENTITY);
    }
    let (st, ..) = b
        .pede_cru(
            "painel",
            Some(&c),
            "PATCH",
            &format!("/plataforma/clinicas/{}", novo_id()),
            Some(json!({ "versao": 1 })),
        )
        .await;
    assert_eq!(st, S::NOT_FOUND);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn uma_sessao_nao_vale_na_outra(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let valor = c.split_once('=').unwrap().1;
    let da_clinica = &b.casas[0].pessoas[&Cargo::Gerencia].token;
    let sem = async |slug: &str, cookie: String, rota: &str| {
        b.pede_cru(slug, Some(&cookie), "GET", rota, None).await.0
    };
    // O token de uma no cookie da outra, dos dois lados.
    assert_eq!(sem("lumiar", format!("silvea_sessao={valor}"), "/eu").await, S::UNAUTHORIZED);
    assert_eq!(sem("lumiar", c.clone(), "/eu").await, S::UNAUTHORIZED);
    assert_eq!(
        sem("painel", format!("silvea_plataforma={da_clinica}"), "/plataforma/clinicas").await,
        S::UNAUTHORIZED
    );
    assert_eq!(
        sem("painel", format!("silvea_sessao={da_clinica}"), "/plataforma/clinicas").await,
        S::UNAUTHORIZED
    );
    // Cada rota no endereço da outra não existe, mesmo com a sessão certa.
    for rota in ["/plataforma/eu", "/plataforma/clinicas", "/plataforma/planos", "/plataforma/historico"] {
        assert_eq!(sem("lumiar", c.clone(), rota).await, S::NOT_FOUND);
        assert_eq!(sem("painel", c.clone(), rota).await, S::OK);
    }
    assert_eq!(sem("painel", format!("silvea_sessao={da_clinica}"), "/eu").await, S::NOT_FOUND);
    let sair = b.pede_cru("painel", Some(&c), "POST", "/plataforma/sair", None).await;
    assert_eq!(sair.0, S::NO_CONTENT);
    assert_eq!(sem("painel", c, "/plataforma/eu").await, S::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn senha_errada_prende_e_pessoa_cortada_cai(dono: PgPool) {
    let b = banca(dono).await;
    let c = entra(&b).await;
    let tenta = async |email: &str, senha: &str| {
        let v = json!({ "email": email, "senha": senha });
        let (st, _, r) = b.pede_cru("painel", None, "POST", "/plataforma/entrar", Some(v)).await;
        (st, codigo(&r).to_owned())
    };
    for email in ["sofia@silvea.exemplo", "ninguem@silvea.exemplo"] {
        for _ in 0..5 {
            assert_eq!(tenta(email, "errada").await, (S::UNPROCESSABLE_ENTITY, "entrada_errada".into()));
        }
        assert_eq!(tenta(email, SENHA).await.0, S::TOO_MANY_REQUESTS, "{email}");
    }
    // Quem já estava dentro continua, até ser cortado.
    assert_eq!(b.pede_cru("painel", Some(&c), "GET", "/plataforma/eu", None).await.0, S::OK);
    sqlx::query("update plataforma_usuarios set ativo = false").execute(&b.dono).await.unwrap();
    assert_eq!(b.pede_cru("painel", Some(&c), "GET", "/plataforma/eu", None).await.0, S::UNAUTHORIZED);
}

/// Consulta de verdade com o papel da plataforma, em toda tabela que existe. Tabela nova já entra aqui sozinha.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn papel_da_plataforma_nao_le_a_clinica(dono: PgPool) {
    let b = banca(dono).await;
    let tabelas: Vec<String> = sqlx::query_scalar(
        "select c.oid::regclass::text from pg_class c join pg_namespace n on n.oid = c.relnamespace \
         where n.nspname = 'public' and c.relkind in ('r','p','v','m') order by 1",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    let mut con = b.dono.acquire().await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "set role silvea_plataforma; set app.clinica = '{}'",
        b.casas[0].id
    )))
    .execute(&mut *con)
    .await
    .unwrap();
    let mut le = vec![];
    for t in &tabelas {
        if sqlx::query(sqlx::AssertSqlSafe(format!("select 1 from {t} limit 1")))
            .fetch_optional(&mut *con)
            .await
            .is_ok()
        {
            le.push(t.as_str());
        }
    }
    let espera = [
        "clinicas",
        "contratos",
        "planos",
        "plataforma_entradas",
        "plataforma_fatores",
        "plataforma_historico",
        "plataforma_passes",
        "plataforma_reservas",
        "plataforma_sessoes",
        "plataforma_usuarios",
    ];
    assert_eq!(le, espera);
    assert!(tabelas.len() > 40, "a lista precisa ser a de verdade: {}", tabelas.len());
    for sql in [
        "update clinicas set nome = 'x'",
        "delete from clinicas",
        "delete from contratos",
        "update plataforma_historico set acao = 'x'",
        "delete from plataforma_historico",
        "update plataforma_usuarios set senha_hash = 'x'",
        "insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash) select id, id, 'x', 'x@x', 'Gerencia', 'x' from clinicas",
        "select nome from usuarios",
    ] {
        assert!(sqlx::raw_sql(sql).execute(&mut *con).await.is_err(), "{sql}");
    }
    sqlx::raw_sql("reset role").execute(&mut *con).await.unwrap();
    // As únicas funções que passam por cima da separação e que ela pode chamar.
    let f: Vec<String> = sqlx::query_scalar(
        "select p.proname::text from pg_proc p join pg_namespace n on n.oid = p.pronamespace \
         where n.nspname = 'public' and p.prosecdef and p.prorettype <> 'trigger'::regtype \
           and has_function_privilege('silvea_plataforma', p.oid, 'execute') order by 1",
    )
    .fetch_all(&mut *con)
    .await
    .unwrap();
    assert_eq!(f, ["prepara_clinica", "uso_da_clinica"]);
    // E o caminho contrário: o papel das clínicas não alcança nada da plataforma.
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    assert!(sqlx::query("select * from plataforma_usuarios").fetch_optional(&mut *tx).await.is_err());
    let mut tx = b.app.tx_da_clinica(b.casas[0].id).await.unwrap();
    assert!(
        sqlx::query("select uso_da_clinica($1)").bind(b.casas[1].id).fetch_optional(&mut *tx).await.is_err()
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn segundo_fator_e_para_todos(dono: PgPool) {
    // O código muda a cada 30 segundos. Virando no meio do teste, o "mesmo código" seria outro, e valeria.
    let seg = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 30;
    if seg > 20 {
        tokio::time::sleep(std::time::Duration::from_secs(30 - seg)).await;
    }
    let b = banca(dono).await;
    let (_, r, segredo) = liga(&b).await;
    let reservas = r["reservas"].as_array().unwrap().clone();
    assert_eq!((reservas.len(), &r["restam"]), (10, &json!(10)));

    let p = senha_certa(&b).await;
    assert_eq!(p["falta"], "codigo");
    let pede = async |rota: &str, c: Value| b.pede_cru("painel", None, "POST", rota, Some(c)).await;
    // Já ligado: a senha sozinha não troca o segredo de ninguém.
    let (st, _, v) = pede("/plataforma/entrar/ligar", json!({ "passe": p["passe"] })).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "fator_ligado"));
    // O código que ligou não entra de novo.
    let (st, _, v) = com_codigo(&b, &p["passe"], &codigo_de(&segredo, 0)).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "codigo_errado"));
    // Reserva entra uma vez.
    let (st, _, v) = com_codigo(&b, &p["passe"], reservas[0].as_str().unwrap()).await;
    assert_eq!((st, &v["restam"], &v["reservas"]), (S::OK, &json!(9), &Value::Null));
    let (st, _, v) = com_codigo(&b, &p["passe"], reservas[1].as_str().unwrap()).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "passe_vencido"), "o passe já serviu");
    let p = senha_certa(&b).await;
    let mut l = vec![];
    for _ in 0..6 {
        l.push(com_codigo(&b, &p["passe"], reservas[0].as_str().unwrap()).await.0);
    }
    let errado = S::UNPROCESSABLE_ENTITY;
    let preso = S::TOO_MANY_REQUESTS;
    assert_eq!(l, [errado, errado, errado, errado, preso, preso]);
    // Preso, nem o certo entra.
    assert_eq!(com_codigo(&b, &p["passe"], reservas[1].as_str().unwrap()).await.0, preso);
    assert_eq!(com_codigo(&b, &json!("x"), "123456").await.0, errado);
    assert_eq!(
        b.pede_com(
            "lumiar",
            None,
            "POST",
            "/plataforma/entrar/codigo",
            Some(json!({ "passe": "x", "codigo": "1" }))
        )
        .await
        .0,
        S::NOT_FOUND
    );
    let guardado: Vec<u8> =
        sqlx::query_scalar("select segredo from plataforma_fatores").fetch_one(&b.dono).await.unwrap();
    assert!(
        guardado.len() > 40
            && !guardado.windows(4).any(|j| segredo.as_str().unwrap().as_bytes().starts_with(j))
    );
}
