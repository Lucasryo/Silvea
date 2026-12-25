//! A entrada por consentimento e cada golpe conhecido contra ela.

use apoio::PIN;
use axum::http::StatusCode;
use nucleo::Cargo;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::{Falso, Mesa, diz};

/// O par do RFC 7636, apêndice B.
const VERIFICADOR: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const DESAFIO: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const VOLTA: &str = "https://programa.example/volta";
const AQUI: &str = "http://lumiar.localhost:8081";

fn embrulha(l: &[(&str, &str)]) -> String {
    let u = nucleo::saida::Url::parse_with_params("http://x/", l).unwrap();
    u.query().unwrap_or_default().to_owned()
}

/// Um programa que se apresenta por um endereço dele.
struct Programa {
    f: Falso,
    id: String,
}
impl Programa {
    async fn novo() -> Self {
        let f = Falso::novo().await;
        let id = format!("{}/programa.json", f.url);
        Self { f, id }
    }
    fn diz(&self, muda: &Value) {
        let mut v = json!({ "client_id": self.id, "client_name": "Programa de Teste", "redirect_uris": [VOLTA, "http://localhost/callback"] });
        for (k, x) in muda.as_object().unwrap() {
            v[k] = x.clone();
        }
        let mut d = diz(200);
        d.corpo = v.to_string();
        self.f.responde([d]);
    }
    fn pedida(&self) -> Value {
        json!({ "client_id": self.id, "redirect_uri": VOLTA, "response_type": "code", "code_challenge": DESAFIO, "code_challenge_method": "S256",
            "state": "abc", "scope": "agenda.ler agenda.marcar", "resource": format!("{AQUI}/mcp") })
    }
}

impl Mesa {
    async fn mostra(&self, p: &Value) -> (StatusCode, Value) {
        let l: Vec<(&str, &str)> =
            p.as_object().unwrap().iter().map(|(k, v)| (k.as_str(), v.as_str().unwrap())).collect();
        self.b.pede(0, Cargo::Gerencia, "GET", &format!("/ligacoes/ia/entrada?{}", embrulha(&l)), None).await
    }
    async fn aceita(&self, p: &Value) -> (StatusCode, Value) {
        let corpo = json!({ "pedida": p, "alcance": ["agenda.ler"], "modo": "le", "dias": 30, "pin": PIN });
        self.b.pede(0, Cargo::Gerencia, "POST", "/ligacoes/ia/entrada", Some(corpo)).await
    }
    async fn form(&self, slug: &str, rota: &str, l: &[(&str, &str)]) -> (StatusCode, Value) {
        let tipo = [("content-type", "application/x-www-form-urlencoded")];
        let (st, h, b) = self.cru(slug, "POST", rota, embrulha(l).into_bytes(), &tipo).await;
        assert!(st == StatusCode::NOT_FOUND || h["cache-control"] == "no-store");
        (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }
    /// Do consentimento ao código.
    async fn codigo(&self, q: &Programa) -> String {
        q.diz(&json!({}));
        let (st, v) = self.aceita(&q.pedida()).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        let u: nucleo::saida::Url = v["vai"].as_str().unwrap().parse().unwrap();
        u.query_pairs().find(|(k, _)| k == "code").unwrap().1.into_owned()
    }
    async fn troca(&self, q: &Programa, codigo: &str, muda: &[(&str, &str)]) -> (StatusCode, Value) {
        let aqui = format!("{AQUI}/mcp");
        let mut l = vec![
            ("grant_type", "authorization_code"),
            ("code", codigo),
            ("redirect_uri", VOLTA),
            ("client_id", q.id.as_str()),
            ("code_verifier", VERIFICADOR),
            ("resource", aqui.as_str()),
        ];
        for m in muda {
            l.iter_mut().find(|x| x.0 == m.0).unwrap().1 = m.1;
        }
        self.form("lumiar", "/oauth/passe", &l).await
    }
    async fn renova(&self, q: &Programa, passe: &str) -> (StatusCode, Value) {
        self.form(
            "lumiar",
            "/oauth/passe",
            &[("grant_type", "refresh_token"), ("refresh_token", passe), ("client_id", &q.id)],
        )
        .await
    }
    async fn vale(&self, slug: &str, passe: &str) -> StatusCode {
        self.rpc(slug, passe, "tools/list", json!({})).await.0
    }
    async fn vivas(&self) -> i64 {
        self.num("select count(*) from ligacoes_chaves where cortada_em is null").await
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn do_endereco_ao_passe_e_a_renovacao(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let q = Programa::novo().await;
    let le = async |r: &str| {
        serde_json::from_slice::<Value>(&m.cru("lumiar", "GET", r, vec![], &[]).await.2).unwrap()
    };
    for r in ["/.well-known/oauth-protected-resource/mcp", "/.well-known/oauth-protected-resource"] {
        let v = le(r).await;
        assert_eq!(
            (&v["resource"], &v["authorization_servers"]),
            (&json!(format!("{AQUI}/mcp")), &json!([AQUI]))
        );
    }
    let v = le("/.well-known/oauth-authorization-server").await;
    assert_eq!((&v["issuer"], &v["code_challenge_methods_supported"]), (&json!(AQUI), &json!(["S256"])));
    assert!(
        v["client_id_metadata_document_supported"] == true
            && v["token_endpoint_auth_methods_supported"] == json!(["none"])
    );

    q.diz(&json!({}));
    let (st, v) = m.mostra(&q.pedida()).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        v["programa"],
        json!({ "nome": "Programa de Teste", "casa": "127.0.0.1", "volta": "programa.example", "so_aqui": false })
    );
    assert_eq!((&v["alcances"], &v["torto"]), (&json!(["agenda.ler", "agenda.marcar"]), &Value::Null));
    assert_eq!(
        v["nao"],
        format!("{VOLTA}?error=access_denied&state=abc&iss=http%3A%2F%2Flumiar.localhost%3A8081")
    );

    let codigo = m.codigo(&q).await;
    let (st, v) = m.troca(&q, &codigo, &[]).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (&v["token_type"], &v["expires_in"], &v["scope"]),
        (&json!("Bearer"), &json!(3600), &json!("agenda.ler"))
    );
    let (a, r) =
        (v["access_token"].as_str().unwrap().to_owned(), v["refresh_token"].as_str().unwrap().to_owned());
    assert_eq!(m.vale("lumiar", &a).await, StatusCode::OK);
    assert_eq!(m.vale("aroeira", &a).await, StatusCode::UNAUTHORIZED, "o passe é de uma clínica só");
    assert_eq!(m.vale("lumiar", &r).await, StatusCode::UNAUTHORIZED, "renovar não é entrar");
    assert_eq!(
        m.fora("lumiar", &a, "GET", "/aberta", Value::Null, &[]).await.0,
        StatusCode::UNAUTHORIZED,
        "nem serve na API"
    );
    // O que a gerência não deixou, a norma diz como pedir.
    let (st, h, _) =
        m.rpc("lumiar", &a, "tools/call", json!({ "name": "ver_recebimentos", "arguments": {} })).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    assert!(
        h["www-authenticate"]
            .to_str()
            .unwrap()
            .contains("error=\"insufficient_scope\", scope=\"dinheiro.ler\"")
    );

    let (st, v) = m.renova(&q, &r).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (a2, r2) =
        (v["access_token"].as_str().unwrap().to_owned(), v["refresh_token"].as_str().unwrap().to_owned());
    assert!(a2 != a && r2 != r && m.vale("lumiar", &a2).await == StatusCode::OK);
    m.faz("update ligacoes_ia_passes set expira_em = now() where tipo = 'acesso'").await;
    assert_eq!(m.vale("lumiar", &a2).await, StatusCode::UNAUTHORIZED, "uma hora, e não mais");

    let l = m.gerencia("GET", "/ligacoes/ia", Value::Null).await;
    let i = &l["itens"][0];
    assert_eq!(
        (&i["de"], &i["entre_de_novo"], &i["modo"]),
        (&json!(format!("127.0.0.1:{}", q.f.url.rsplit(':').next().unwrap())), &json!(false), &json!("le"))
    );
    // A própria IA se desliga, e a resposta não conta nada a quem chuta.
    assert_eq!(m.form("lumiar", "/oauth/sair", &[("token", "slr_nada")]).await.0, StatusCode::OK);
    assert_eq!(m.vivas().await, 1);
    assert_eq!(m.form("lumiar", "/oauth/sair", &[("token", &r2)]).await.0, StatusCode::OK);
    assert_eq!(m.vivas().await, 0);
    assert_eq!(m.renova(&q, &r2).await.1["error"], "invalid_grant");
    // O banco só tem resumos.
    let t: String = sqlx::query_scalar("select (select json_agg(p)::text from ligacoes_ia_passes p) || (select json_agg(c)::text from ligacoes_ia_codigos c)")
        .fetch_one(&m.b.dono)
        .await
        .unwrap();
    assert!(!t.contains(&a[4..]) && !t.contains(&r2[4..]) && !t.contains(&codigo[4..]));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn codigo_roubado_nao_serve(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let q = Programa::novo().await;
    // Prova errada, volta trocada, outro programa: o código morre na primeira, e a chave vai junto.
    let outra = "e".repeat(43);
    for muda in [
        ("code_verifier", outra.as_str()),
        ("redirect_uri", "https://golpe.example/volta"),
        ("client_id", "https://golpe.example/x"),
    ] {
        let codigo = m.codigo(&q).await;
        let (st, v) = m.troca(&q, &codigo, &[muda]).await;
        assert_eq!((st, &v["error"]), (StatusCode::BAD_REQUEST, &json!("invalid_grant")), "{muda:?}");
        assert_eq!(
            m.troca(&q, &codigo, &[]).await.1["error"],
            "invalid_grant",
            "não há segunda tentativa: {muda:?}"
        );
        assert_eq!(m.vivas().await, 0, "{muda:?}");
    }
    // Usado duas vezes: o primeiro passe também para.
    let codigo = m.codigo(&q).await;
    let (_, v) = m.troca(&q, &codigo, &[]).await;
    let a = v["access_token"].as_str().unwrap().to_owned();
    assert_eq!(m.vale("lumiar", &a).await, StatusCode::OK);
    assert_eq!(m.troca(&q, &codigo, &[]).await.1["error"], "invalid_grant");
    assert_eq!(m.vale("lumiar", &a).await, StatusCode::UNAUTHORIZED);
    // Vencido.
    let codigo = m.codigo(&q).await;
    m.faz("update ligacoes_ia_codigos set expira_em = now()").await;
    assert_eq!(m.troca(&q, &codigo, &[]).await.1["error"], "invalid_grant");
    // Na casa do vizinho o código não existe, e não gasta o de verdade.
    let codigo = m.codigo(&q).await;
    let l = [
        ("grant_type", "authorization_code"),
        ("code", codigo.as_str()),
        ("redirect_uri", VOLTA),
        ("client_id", q.id.as_str()),
        ("code_verifier", VERIFICADOR),
    ];
    assert_eq!(m.form("aroeira", "/oauth/passe", &l).await.1["error"], "invalid_grant");
    // Para outro endereço, nem começa.
    assert_eq!(
        m.troca(&q, &codigo, &[("resource", "http://aroeira.localhost:8081/mcp")]).await.1["error"],
        "invalid_target"
    );
    assert_eq!(m.troca(&q, &codigo, &[]).await.0, StatusCode::OK);
    assert_eq!(
        m.form("lumiar", "/oauth/passe", &[("grant_type", "password")]).await.1["error"],
        "unsupported_grant_type"
    );
    assert_eq!(
        m.form("lumiar", "/oauth/passe", &[("grant_type", "authorization_code")]).await.1["error"],
        "invalid_request"
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn passe_trocado_e_usado_de_novo_corta_tudo(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let q = Programa::novo().await;
    let entra = async || {
        let c = m.codigo(&q).await;
        let v = m.troca(&q, &c, &[]).await.1;
        v["refresh_token"].as_str().unwrap().to_owned()
    };
    let r = entra().await;
    let novo = m.renova(&q, &r).await.1["access_token"].as_str().unwrap().to_owned();
    // Dois pedidos que se cruzaram: o segundo não vale, e nada cai.
    assert_eq!(m.renova(&q, &r).await.1["error"], "invalid_grant");
    assert_eq!(m.vale("lumiar", &novo).await, StatusCode::OK);
    m.faz(
        "update ligacoes_ia_passes set trocado_em = now() - interval '1 minute' where trocado_em is not null",
    )
    .await;
    assert_eq!(m.renova(&q, &r).await.1["error"], "invalid_grant");
    assert_eq!(m.vale("lumiar", &novo).await, StatusCode::UNAUTHORIZED, "cópia usada: ninguém fica");
    assert_eq!(m.num("select count(*) from auditoria where acao = 'cortou' and usuario_id is null").await, 1);
    // Outro programa com o passe deste.
    let r = entra().await;
    let l = [
        ("grant_type", "refresh_token"),
        ("refresh_token", r.as_str()),
        ("client_id", "https://golpe.example/x"),
    ];
    assert_eq!(m.form("lumiar", "/oauth/passe", &l).await.1["error"], "invalid_grant");
    assert_eq!(m.vivas().await, 0);
    // Cortada na tela, não renova.
    let r = entra().await;
    let l = m.gerencia("GET", "/ligacoes/ia", Value::Null).await;
    m.gerencia(
        "DELETE",
        &format!("/ligacoes/chaves/{}", l["itens"][0]["id"].as_str().unwrap()),
        json!({ "motivo": "Não uso mais" }),
    )
    .await;
    assert_eq!(m.renova(&q, &r).await.1["error"], "invalid_grant");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn programa_que_nao_prova_quem_e_nao_entra(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let q = Programa::novo().await;
    let mut p = q.pedida();
    // O documento é de outro, ou não declara a volta.
    for muda in [
        json!({ "client_id": "https://claude.ai/x" }),
        json!({ "redirect_uris": ["https://programa.example/outra"] }),
        json!({ "redirect_uris": null }),
    ] {
        q.diz(&muda);
        let (st, v) = m.mostra(&p).await;
        assert_eq!(
            (st, &v["erro"]["codigo"]),
            (StatusCode::UNPROCESSABLE_ENTITY, &json!("programa_invalido")),
            "{muda}"
        );
        assert!(!v.to_string().contains("nao\""), "sem volta conferida, ninguém é levado a lugar nenhum");
    }
    // Desvio, erro e resposta que não é documento.
    for st in [302, 404, 200] {
        q.f.responde([diz(st)]);
        assert_eq!(m.mostra(&p).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }
    q.f.tira();
    // Endereço que não serve nem é buscado.
    for ruim in [
        "",
        "claude",
        "ftp://x/y",
        &format!("{}/", q.f.url),
        &format!("{}/a/../programa.json", q.f.url),
        &format!("{}#x", q.id),
    ] {
        p["client_id"] = (*ruim).into();
        assert_eq!(m.mostra(&p).await.0, StatusCode::UNPROCESSABLE_ENTITY, "{ruim}");
    }
    assert!(q.f.tira().is_empty());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pedido_torto_ou_grande_demais_nao_vira_codigo(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let q = Programa::novo().await;
    // O que está torto volta para o programa com o erro da norma, e aceitar é recusado.
    for (campo, ruim, erro) in [
        ("code_challenge_method", "plain", "invalid_request"),
        ("code_challenge", "", "invalid_request"),
        ("response_type", "token", "unsupported_response_type"),
        ("resource", "http://aroeira.localhost:8081/mcp", "invalid_target"),
    ] {
        let mut p = q.pedida();
        p[campo] = ruim.into();
        q.diz(&json!({}));
        let (st, v) = m.mostra(&p).await;
        assert!(
            st == StatusCode::OK && v["torto"].is_string() && v["nao"].as_str().unwrap().contains(erro),
            "{campo}: {v}"
        );
        q.diz(&json!({}));
        assert_eq!(m.aceita(&p).await.0, StatusCode::UNPROCESSABLE_ENTITY, "{campo}");
    }
    // Mais do que o programa pediu, sem PIN certo, ou sem ser da gerência.
    let p = q.pedida();
    let corpo = json!({ "pedida": p, "alcance": ["dinheiro.ler"], "modo": "le", "dias": 30, "pin": PIN });
    let (_, v) = m.b.pede(0, Cargo::Gerencia, "POST", "/ligacoes/ia/entrada", Some(corpo.clone())).await;
    assert_eq!(v["erro"]["codigo"], "alcance_invalido");
    let corpo = json!({ "pedida": p, "alcance": ["agenda.ler"], "modo": "le", "dias": 30, "pin": "0000" });
    let (_, v) = m.b.pede(0, Cargo::Gerencia, "POST", "/ligacoes/ia/entrada", Some(corpo.clone())).await;
    assert_eq!(v["erro"]["codigo"], "pin_errado");
    assert_eq!(
        m.b.pede(0, Cargo::Recepcao, "POST", "/ligacoes/ia/entrada", Some(corpo)).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(m.num("select count(*) from ligacoes_chaves").await, 0);
    // O computador de quem liga, em qualquer porta.
    let mut p = q.pedida();
    p["redirect_uri"] = "http://localhost:51234/callback".into();
    q.diz(&json!({}));
    assert_eq!(m.mostra(&p).await.1["programa"]["so_aqui"], true);
}

/// O erro de uma rede não gasta a vez de outra, e passe que vale não gasta a de ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cada_rede_tem_a_sua_conta_de_passes(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    let q = Programa::novo().await;
    let pede = async |rede: &str, rota: &str, corpo: String| {
        let cabeca = [("x-real-ip", rede), ("content-type", "application/x-www-form-urlencoded")];
        let (st, _, b) = m.cru("lumiar", "POST", rota, corpo.into_bytes(), &cabeca).await;
        (st, serde_json::from_slice::<Value>(&b).unwrap_or(Value::Null))
    };
    let codigo = m.codigo(&q).await;
    let (st, mut v) = m.troca(&q, &codigo, &[]).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    // O minuto pode virar no meio, então cada volta tem mais que o dobro do que cabe.
    for (rota, corpo) in [
        ("/oauth/passe", "grant_type=refresh_token&refresh_token=slr_nada"),
        ("/oauth/sair", "token=slr_nada"),
    ] {
        let rede = if rota.ends_with("passe") { "203.0.113.7" } else { "203.0.113.8" };
        let mut ultimo = StatusCode::OK;
        for _ in 0..65 {
            ultimo = pede(rede, rota, corpo.into()).await.0;
        }
        assert_eq!(ultimo, StatusCode::TOO_MANY_REQUESTS, "{rota}");
    }
    for _ in 0..35 {
        let corpo = format!(
            "grant_type=refresh_token&refresh_token={}&client_id={}",
            v["refresh_token"].as_str().unwrap(),
            q.id.replace(':', "%3A").replace('/', "%2F")
        );
        let (st, novo) = pede("198.51.100.4", "/oauth/passe", corpo).await;
        assert_eq!(st, StatusCode::OK, "{novo}");
        v = novo;
    }
}
