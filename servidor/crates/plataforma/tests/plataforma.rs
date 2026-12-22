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
/// As clínicas da banca nascem sem contrato. Aqui elas viram clientes.
async fn contrata(b: &Banca) {
    sqlx::query(
        "insert into contratos (clinica_id, plano_id, situacao, passo, responsavel) \
         select id, 'essencial', 'ativa', 5, 'Sofia Lins' from clinicas",
    )
    .execute(&b.dono)
    .await
    .unwrap();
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
    for rota in [
        "/plataforma/eu",
        "/plataforma/clinicas",
        "/plataforma/planos",
        "/plataforma/historico",
        "/plataforma/recursos",
        "/plataforma/recursos/estoque",
        "/plataforma/cobranca",
        "/plataforma/equipe",
        "/plataforma/comunicados",
        "/plataforma/sistema",
    ] {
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
        "comunicados",
        "contratos",
        "planos",
        "plataforma_entradas",
        "plataforma_falhas",
        "plataforma_fatores",
        "plataforma_faturas",
        "plataforma_historico",
        "plataforma_marcas",
        "plataforma_passes",
        "plataforma_pulsos",
        "plataforma_reservas",
        "plataforma_sessoes",
        "plataforma_uso_dias",
        "plataforma_uso_horas",
        "plataforma_usuarios",
        "recursos",
        "recursos_clinica",
        "recursos_pedidos",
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
        // Conta quantas pessoas usaram, sem saber quem.
        "select usuario_id from plataforma_uso_dias",
        "delete from plataforma_faturas",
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
    assert_eq!(f, ["modulos_das_clinicas", "prepara_clinica", "uso_da_clinica"]);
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
        std::thread::sleep(std::time::Duration::from_secs(30 - seg));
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

fn acha<'a>(l: &'a Value, campo: &str, vale: &str) -> &'a Value {
    l.as_array().unwrap().iter().find(|x| x[campo] == vale).unwrap_or(&Value::Null)
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn liga_e_desliga_por_clinica(dono: PgPool) {
    let b = banca(dono).await;
    contrata(&b).await;
    let c = entra(&b).await;
    let g = Cargo::Gerencia;
    let pede = async |metodo: &str, rota: &str, corpo: Option<Value>| {
        let (st, _, v) = b.pede_cru("painel", Some(&c), metodo, rota, corpo).await;
        (st, v)
    };
    // O que a clínica vê: o estado e o porquê.
    let ve = async |n: usize, m: &str| {
        let r = b.pede(n, g, "GET", "/modulos", None).await.1;
        let x = acha(&r["itens"], "id", m).clone();
        (x["estado"].as_str().unwrap().to_owned(), x["fora"].clone())
    };
    let plano = |e: &str| (e.to_owned(), Value::Null);
    let da = format!("/plataforma/clinicas/{}/recursos", b.casas[0].id);
    assert_eq!(ve(0, "estoque").await, plano("ligado"));

    // Tirar vale na hora, sem esperar a memória vencer, e só naquela clínica.
    let (st, r) = pede("PUT", &format!("{da}/estoque"), Some(json!({ "versao": 0, "estado": "fora" }))).await;
    let x = acha(&r["itens"], "id", "estoque");
    assert_eq!(
        (st, &x["usa"], &x["fora"], &x["excecao"]),
        (S::OK, &json!(false), &json!("plano"), &json!("fora"))
    );
    assert_eq!(ve(0, "estoque").await, ("desligado".into(), json!("plano")));
    assert_eq!(ve(1, "estoque").await, plano("ligado"));
    let liga = json!({ "versao": 0, "estado": "ligado", "cargos": [], "usuarios": [], "porcentagem": 100 });
    let r = b.pede(0, g, "PUT", "/modulos/estoque", Some(liga.clone())).await;
    assert_eq!((r.0, codigo(&r.1)), (S::CONFLICT, "fora_do_plano"), "a gerência não passa por cima");

    // A gerência pede, a Silvea empresta por uns dias, e o pedido fica respondido.
    let pedir = async |quem, m: &str| b.pede(0, quem, "POST", &format!("/modulos/{m}/pedir"), None).await;
    assert_eq!(pedir(Cargo::Recepcao, "estoque").await.0, S::FORBIDDEN);
    assert_eq!(codigo(&pedir(g, "recados").await.1), "ja_alcanca");
    for _ in 0..2 {
        assert_eq!(pedir(g, "estoque").await.0, S::NO_CONTENT, "pedir de novo não muda nada");
    }
    let r = pede("GET", "/plataforma/recursos", None).await.1;
    let x = acha(&r["itens"], "id", "estoque");
    assert_eq!((&x["pediram"], x["mapa"].as_str().unwrap().len()), (&json!(1), b.casas.len()), "{x}");
    assert!(x["mapa"].as_str().unwrap().contains('f') && x["mapa"].as_str().unwrap().contains('u'));
    let ate = time::OffsetDateTime::now_utc().date() + time::Duration::days(14);
    let empresta = json!({ "versao": 1, "estado": "ligado", "ate": ate.to_string() });
    let r = pede("PUT", &format!("{da}/estoque"), Some(empresta.clone())).await.1;
    let x = acha(&r["itens"], "id", "estoque");
    assert_eq!((&x["usa"], &x["ate"], &x["pediu"]), (&json!(true), &json!(ate.to_string()), &Value::Null));
    assert_eq!(pede("PUT", &format!("{da}/estoque"), Some(empresta)).await.0, S::CONFLICT, "versão antiga");
    assert_eq!(ve(0, "estoque").await, plano("ligado"));
    let l = pede("GET", "/plataforma/clinicas", None).await.1;
    assert!(l["itens"].as_array().unwrap().iter().any(|c| c["experimenta"][0]["modulo"] == "estoque"), "{l}");
    // O prazo passou: volta a valer o plano, sem ninguém fazer nada.
    sqlx::query("update recursos_clinica set ate = current_date - 3").execute(&b.dono).await.unwrap();
    sqlx::query("update planos set fora = '{estoque}'").execute(&b.dono).await.unwrap();
    b.app.esquece_modulos_de_todas();
    assert_eq!(ve(0, "estoque").await, ("desligado".into(), json!("plano")));
    sqlx::query("update planos set fora = '{}'").execute(&b.dono).await.unwrap();

    // Dar o que vem desligado já entrega ligado, com aquilo de que depende.
    let r = pede("PUT", &format!("{da}/infusao"), Some(json!({ "versao": 0, "estado": "ligado" }))).await.1;
    assert_eq!(acha(&r["itens"], "id", "infusao")["usa"], true);
    assert_eq!(ve(0, "infusao").await, plano("ligado"));
    // E a gerência continua podendo desligar o que ganhou.
    let mut desliga = liga.clone();
    desliga["estado"] = json!("desligado");
    let r = b.pede(0, g, "PUT", "/modulos/infusao", Some(desliga)).await;
    assert_eq!(r.0, S::OK, "{}", r.1);
    assert_eq!(ve(0, "infusao").await, plano("desligado"));

    // Parar em todas vence a exceção, pede motivo, e a clínica lê o motivo.
    let para = |motivo: Option<&str>, v| json!({ "versao": v, "alcance": "nenhuma", "motivo": motivo });
    let r = pede("PUT", "/plataforma/recursos/recados", Some(para(None, 0))).await;
    assert_eq!(codigo(&r.1), "falta_motivo");
    let r = pede("PUT", "/plataforma/recursos/recados", Some(para(Some("Conserto até amanhã."), 0))).await.1;
    assert!(r["clinicas"].as_array().unwrap().iter().all(|c| c["fora"] == "parado"), "{r}");
    assert_eq!(ve(1, "recados").await, ("desligado".into(), json!("parado")));
    let r = b.pede(1, g, "GET", "/modulos", None).await.1;
    assert_eq!(r["motivos"]["recados"], "Conserto até amanhã.");
    assert_eq!(codigo(&b.pede(1, g, "PUT", "/modulos/recados", Some(liga)).await.1), "parado");
    // Aos poucos: entra quem está abaixo da porcentagem, e o painel mostra quem é.
    let r = pede(
        "PUT",
        "/plataforma/recursos/recados",
        Some(json!({ "versao": 1, "alcance": "parte", "porcentagem": 50 })),
    )
    .await
    .1;
    for c in r["clinicas"].as_array().unwrap() {
        assert_eq!(c["usa"].as_bool().unwrap(), c["lugar"].as_i64().unwrap() < 50, "{c}");
    }
    assert_eq!(
        codigo(&pede("PUT", "/plataforma/recursos/agenda", Some(para(Some("x y z"), 0))).await.1),
        "fixo"
    );
    let r =
        pede("PUT", "/plataforma/recursos/recados", Some(json!({ "versao": 2, "alcance": "todas" }))).await;
    assert_eq!((r.0, &r.1["motivo"]), (S::OK, &Value::Null));
    assert_eq!(ve(1, "recados").await, plano("ligado"));
    let h = pede("GET", "/plataforma/historico", None).await.1;
    assert!(
        h["itens"].as_array().unwrap().iter().filter(|x| x["acao"] == "mudou_recurso").count() == 3,
        "{h}"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cobra_avisa_e_cuida_da_equipe(dono: PgPool) {
    let seg = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() % 30;
    if seg > 20 {
        std::thread::sleep(std::time::Duration::from_secs(30 - seg));
    }
    let b = banca(dono).await;
    contrata(&b).await;
    let (c, _, segredo) = liga(&b).await;
    let pede = async |metodo: &str, rota: &str, corpo: Option<Value>| {
        let (st, _, v) = b.pede_cru("painel", Some(&c), metodo, rota, corpo).await;
        (st, v)
    };
    let id = b.casas[0].id;
    // Contrato: valor combinado, dia, contato. Em branco limpa, e negativo volta ao preço do plano.
    let rota = format!("/plataforma/clinicas/{id}");
    let muda = async |v: Value| pede("PATCH", &rota, Some(v)).await;
    let r = muda(json!({ "versao": 1, "valor": 99_00, "dia_vence": 5, "telefone": "(21) 99999-0000", "email": "a@b.c" })).await.1;
    assert_eq!(
        (&r["valor"], &r["dia_vence"], &r["telefone"]),
        (&json!(9900), &json!(5), &json!("21999990000")),
        "{r}"
    );
    assert_eq!(codigo(&muda(json!({ "versao": 2, "dia_vence": 30 })).await.1), "dia_invalido");
    assert_eq!(codigo(&muda(json!({ "versao": 2, "telefone": "12" })).await.1), "telefone_invalido");
    let mes = pede("GET", "/plataforma/cobranca", None).await.1;
    let dela = acha(&mes["itens"], "id", &id.to_string());
    assert_eq!(
        (&dela["valor"], &dela["situacao"], &dela["combinado"]),
        (&json!(9900), &json!("aberta"), &json!(true)),
        "{mes}"
    );
    let fatura = format!("/plataforma/cobranca/{id}/{}", &mes["mes"].as_str().unwrap()[..7]);
    let paga = json!({ "versao": 0, "situacao": "paga", "valor": 9900, "como": "Pix" });
    let r = pede("PUT", &fatura, Some(paga.clone())).await;
    assert_eq!((r.0, &r.1["em"], &r.1["versao"]), (S::OK, &mes["hoje"], &json!(1)), "{}", r.1);
    assert_eq!(pede("PUT", &fatura, Some(paga)).await.0, S::CONFLICT, "não marca duas vezes");
    let m = pede("GET", "/plataforma/cobranca", None).await.1;
    assert_eq!(m["meses"][5]["recebido"], 9900);
    // Mudar o combinado não muda o que já foi pago.
    muda(json!({ "versao": 2, "valor": -1 })).await;
    let m = pede("GET", "/plataforma/cobranca", None).await.1;
    assert_eq!(acha(&m["itens"], "id", &id.to_string())["valor"], 9900);
    let desfaz = json!({ "versao": 1, "situacao": "aberta", "valor": 9900 });
    assert_eq!(pede("PUT", &fatura, Some(desfaz)).await.1["em"], Value::Null);
    let futuro = json!({ "versao": 2, "situacao": "paga", "valor": 1, "em": "2999-01-01" });
    assert_eq!(codigo(&pede("PUT", &fatura, Some(futuro)).await.1), "dia_futuro");
    let nada = format!("/plataforma/cobranca/{}/2026-12", novo_id());
    assert_eq!(
        pede("PUT", &nada, Some(json!({ "versao": 0, "situacao": "perdoada", "valor": 1 }))).await.0,
        S::NOT_FOUND
    );

    // Plano: o que sai dele sai da clínica, e a base não sai.
    let p = pede("GET", "/plataforma/planos", None).await.1["itens"][0].clone();
    let do_plano = format!("/plataforma/planos/{}", p["id"].as_str().unwrap());
    let mut novo = p.clone();
    novo["fora"] = json!(["estoque", "agenda"]);
    assert_eq!(codigo(&pede("PUT", &do_plano, Some(novo.clone())).await.1), "recurso_da_base");
    novo["fora"] = json!(["estoque"]);
    assert_eq!(pede("PUT", &do_plano, Some(novo.clone())).await.1["fora"], json!(["estoque"]));
    assert_eq!(pede("PUT", &do_plano, Some(novo)).await.0, S::CONFLICT);

    // Recado: a clínica vê na hora, some ao recolher, e o de uma clínica não chega à outra.
    let ve = async |n: usize| {
        b.pede(n, Cargo::Recepcao, "GET", "/comunicados", None).await.1["itens"].as_array().unwrap().len()
    };
    let amanha = (time::OffsetDateTime::now_utc() + time::Duration::days(1))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let r = pede(
        "POST",
        "/plataforma/comunicados",
        Some(json!({ "texto": "Hoje às 23h o sistema para por 10 minutos.", "ate": amanha })),
    )
    .await;
    assert_eq!((r.0, ve(0).await, ve(1).await), (S::CREATED, 1, 1), "{}", r.1);
    let so = json!({ "texto": "Só para vocês.", "ate": amanha, "clinica_id": id });
    pede("POST", "/plataforma/comunicados", Some(so)).await;
    assert_eq!((ve(0).await, ve(1).await), (2, 1));
    let recolhe = format!("/plataforma/comunicados/{}/recolher", r.1["id"].as_str().unwrap());
    assert_eq!(pede("POST", &recolhe, None).await.0, S::NO_CONTENT);
    assert_eq!((ve(0).await, ve(1).await), (1, 0));
    assert_eq!(
        pede(
            "POST",
            &format!("/plataforma/clinicas/{id}/anotar"),
            Some(json!({ "texto": "Ligar em janeiro." }))
        )
        .await
        .0,
        S::NO_CONTENT
    );

    // Equipe: sem o código não entra ninguém, e ninguém corta o próprio acesso.
    let nova =
        |codigo: &str| Some(json!({ "nome": "Ari Lopes", "email": "ari@silvea.exemplo", "codigo": codigo }));
    let r = pede("POST", "/plataforma/equipe", nova("000000")).await;
    assert!(!r.0.is_success(), "{}", r.1);
    let r = pede("POST", "/plataforma/equipe", nova(&codigo_de(&segredo, 1))).await;
    assert_eq!((r.0, r.1["senha_inicial"].as_str().unwrap().len()), (S::CREATED, 19), "{}", r.1);
    let l = pede("GET", "/plataforma/equipe", None).await.1;
    let eu = acha(&l["itens"], "nome", "Sofia Lins")["id"].as_str().unwrap().to_owned();
    assert_eq!(acha(&l["itens"], "nome", "Ari Lopes")["com_fator"], false);
    let r =
        pede("PATCH", &format!("/plataforma/equipe/{eu}"), Some(json!({ "ativo": false, "codigo": "1" })))
            .await;
    assert_eq!(codigo(&r.1), "proprio_acesso");
    let login = json!({ "email": "ari@silvea.exemplo", "senha": r.1 });
    assert_ne!(b.pede_cru("painel", None, "POST", "/plataforma/entrar", Some(login)).await.0, S::OK);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conta_a_saude_sem_saber_de_quem(dono: PgPool) {
    async fn quebra(nucleo::sessao::Quem(_): nucleo::sessao::Quem) -> S {
        S::INTERNAL_SERVER_ERROR
    }
    let hash = nucleo::senha::embaralha(SENHA.into()).await.unwrap();
    sqlx::query("insert into plataforma_usuarios (id, nome, email, senha_hash) values ($1, 'Sofia Lins', 'sofia@silvea.exemplo', $2)")
        .bind(novo_id()).bind(hash).execute(&dono).await.unwrap();
    let b = Banca::nova_com(dono, |app| {
        let mede = axum::middleware::from_fn_with_state(app.clone(), nucleo::medidas::mede);
        plataforma::rotas(&app)
            .merge(identidade::rotas())
            .route("/quebra/{id}", axum::routing::get(quebra))
            .layer(axum::middleware::from_fn_with_state(app.clone(), plataforma::separa))
            .layer(mede)
            .with_state(app)
    })
    .await;
    contrata(&b).await;
    let c = entra(&b).await;
    for _ in 0..6 {
        b.pede(0, Cargo::Gerencia, "GET", "/quebra/segredo-do-paciente", None).await;
        b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await;
    }
    plataforma::bate_ja(&b.app).await.unwrap();
    b.pede(1, Cargo::Recepcao, "GET", "/eu", None).await;
    plataforma::bate_ja(&b.app).await.unwrap();
    sqlx::query("insert into plataforma_marcas (nome, certo, quando) values ('copia', true, now() - interval '3 days')")
        .execute(&b.dono).await.unwrap();
    let (st, _, r) = b.pede_cru("painel", Some(&c), "GET", "/plataforma/sistema", None).await;
    assert_eq!(st, S::OK, "{r}");
    assert_eq!(r["servidores"].as_array().unwrap().len(), 1);
    assert_eq!(
        (&r["falhas"][0]["rota"], &r["falhas"][0]["quantas"]),
        (&json!("GET /quebra/{id}"), &json!(6))
    );
    assert!(!r.to_string().contains("segredo-do-paciente"));
    let casa = acha(&r["movimento"], "id", &b.casas[0].id.to_string());
    assert_eq!(
        (&casa["pedidos"], &casa["falhas"], &casa["pessoas"], &casa["agora"]),
        (&json!(12), &json!(6), &json!(2), &json!(true)),
        "{r}"
    );
    let linha = r["linha"].as_array().unwrap();
    assert_eq!(linha.iter().map(|t| t["falhas"].as_i64().unwrap()).sum::<i64>(), 6);
    assert!(linha.iter().all(|t| (1..=288).contains(&t["i"].as_i64().unwrap())));
    let titulos: Vec<&str> =
        r["alertas"].as_array().unwrap().iter().map(|a| a["titulo"].as_str().unwrap()).collect();
    assert_eq!(titulos, ["Muitos pedidos falhando", "Sem cópia nova fora da máquina"]);
    let l = b.pede_cru("painel", Some(&c), "GET", "/plataforma/clinicas", None).await.2;
    assert_eq!(acha(&l["itens"], "id", &b.casas[0].id.to_string())["uso"][13], 2, "{l}");
}
