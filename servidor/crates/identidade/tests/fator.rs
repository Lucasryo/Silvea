#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use apoio::{Banca, PIN, codigo_de};
use axum::http::{HeaderMap, StatusCode as S, header};
use nucleo::{Cargo, senha};
use serde_json::{Value, json};
use sqlx::PgPool;

const SENHA: &str = "senha certa";

async fn banca(dono: PgPool) -> Banca {
    let b = Banca::nova(dono, identidade::rotas().merge(identidade::rota_de_entrar())).await;
    let h = senha::embaralha(SENHA.into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
    b
}
fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}
fn cookies(h: &HeaderMap) -> Vec<String> {
    h.get_all(header::SET_COOKIE).iter().map(|v| v.to_str().unwrap().to_owned()).collect()
}
async fn entra(b: &Banca, cookie: Option<&str>) -> (S, HeaderMap, Value) {
    let c = json!({ "email": "recepcao@lumiar.exemplo", "senha": SENHA });
    b.pede_cru("lumiar", cookie, "POST", "/entrar", Some(c)).await
}
async fn com_codigo(b: &Banca, passe: &Value, codigo: &str, confiar: bool) -> (S, HeaderMap, Value) {
    let c = json!({ "passe": passe, "codigo": codigo, "confiar": confiar });
    b.pede_cru("lumiar", None, "POST", "/entrar/codigo", Some(c)).await
}
/// Liga o da recepção por dentro. Devolve o segredo e as reservas.
async fn liga(b: &Banca) -> (Value, Vec<Value>) {
    let (st, r) = b.pede(0, Cargo::Recepcao, "POST", "/eu/fator", Some(json!({ "senha": SENHA }))).await;
    assert_eq!(st, S::OK, "{r}");
    assert!(
        r["otpauth"].as_str().unwrap().starts_with("otpauth://totp/lumiar:recepcao%40lumiar.exemplo?secret=")
    );
    let c = json!({ "codigo": codigo_de(&r["segredo"], -1) });
    let (st, v) = b.pede(0, Cargo::Recepcao, "POST", "/eu/fator/confirmar", Some(c)).await;
    assert_eq!(st, S::OK, "{v}");
    (r["segredo"].clone(), v["reservas"].as_array().unwrap().clone())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn liga_entra_confia_e_desliga(dono: PgPool) {
    let b = banca(dono).await;
    let r = Cargo::Recepcao;
    let eu = async || b.pede(0, r, "GET", "/eu/fator", None).await.1;
    assert_eq!((&eu().await["ligado"], &eu().await["disponivel"]), (&json!(false), &json!(true)));
    let (st, v) = b.pede(0, r, "POST", "/eu/fator", Some(json!({ "senha": "outra" }))).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "senha_errada"));
    // Começou e não confirmou: a entrada continua como era.
    let (st, _) = b.pede(0, r, "POST", "/eu/fator", Some(json!({ "senha": SENHA }))).await;
    assert_eq!(st, S::OK);
    assert_eq!(entra(&b, None).await.0, S::NO_CONTENT);

    let (segredo, reservas) = liga(&b).await;
    assert_eq!(reservas.len(), 10);
    assert_eq!((&eu().await["ligado"], &eu().await["reservas"]), (&json!(true), &json!(10)));
    let n: i64 = sqlx::query_scalar("select count(*) from sessoes s join usuarios u on u.id = s.usuario_id and u.cargo = 'Recepcao' where s.clinica_id = $1")
        .bind(b.casas[0].id).fetch_one(&b.dono).await.unwrap();
    assert_eq!(n, 1, "a tela que tinha entrado só com a senha caiu");

    let (st, h, p) = entra(&b, None).await;
    assert_eq!((st, &p["falta"], cookies(&h).len()), (S::OK, &json!("codigo"), 0), "{p}");
    // Outra pessoa da casa não usa o passe para trocar o segredo.
    let (st, _, v) =
        b.pede_cru("lumiar", None, "POST", "/entrar/ligar", Some(json!({ "passe": p["passe"] }))).await;
    assert_eq!((st, codigo(&v)), (S::CONFLICT, "fator_ligado"));
    // O passe de uma clínica não vale na outra.
    let c = json!({ "passe": p["passe"], "codigo": codigo_de(&segredo, 0) });
    let (st, v) = b.pede_com("aroeira", None, "POST", "/entrar/codigo", Some(c)).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "passe_vencido"));

    let certo = codigo_de(&segredo, 0);
    let (st, h, v) = com_codigo(&b, &p["passe"], &certo, true).await;
    assert_eq!((st, &v["reservas"], &v["restam"]), (S::OK, &Value::Null, &json!(10)), "{v}");
    let mut l = cookies(&h);
    l.retain(|c| !c.starts_with("silvea_visto_"));
    assert!(l[0].starts_with("silvea_sessao=") && l[1].starts_with("silvea_aparelho_"), "{l:?}");
    assert!(
        l[1].contains("Path=/api/v1/entrar;")
            && l[1].contains("HttpOnly")
            && l[1].contains("Max-Age=2592000")
    );
    let sessao = l[0].split(';').next().unwrap();
    assert_eq!(b.pede_cru("lumiar", Some(sessao), "GET", "/eu", None).await.0, S::OK);

    // O mesmo código não entra de novo, nem com outro passe.
    let (_, _, p) = entra(&b, None).await;
    let (st, _, v) = com_codigo(&b, &p["passe"], &certo, false).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "codigo_errado"));
    // Reserva entra uma vez só, escrita de qualquer jeito.
    let r0 = reservas[0].as_str().unwrap().to_lowercase().replace('-', " ");
    let (st, _, v) = com_codigo(&b, &p["passe"], &r0, false).await;
    assert_eq!((st, &v["restam"]), (S::OK, &json!(9)));
    let (_, _, p) = entra(&b, None).await;
    assert_eq!(com_codigo(&b, &p["passe"], &r0, false).await.0, S::UNPROCESSABLE_ENTITY);

    // Aparelho de confiança entra só com a senha, até alguém mandar esquecer.
    let aparelho = l[1].split(';').next().unwrap();
    assert_eq!(entra(&b, Some(aparelho)).await.0, S::NO_CONTENT);
    let a = eu().await["aparelhos"].clone();
    assert_eq!(a.as_array().unwrap().len(), 1, "{a}");
    let (st, v) = b.pede(0, r, "POST", "/eu/aparelhos/esquecer", Some(json!({ "id": a[0]["id"] }))).await;
    assert_eq!((st, &v["esquecidos"]), (S::OK, &json!(1)));
    assert_eq!(entra(&b, Some(aparelho)).await.2["falta"], "codigo");

    // Desligar pede a senha e o código.
    let c = json!({ "senha": SENHA, "codigo": "000000" });
    assert_eq!(codigo(&b.pede(0, r, "POST", "/eu/fator/desligar", Some(c)).await.1), "codigo_errado");
    let c = json!({ "senha": SENHA, "codigo": reservas[1] });
    assert_eq!(b.pede(0, r, "POST", "/eu/fator/desligar", Some(c)).await.0, S::NO_CONTENT);
    assert_eq!(entra(&b, None).await.0, S::NO_CONTENT);
    let l: Vec<String> = sqlx::query_scalar(
        "select acao from auditoria where acao like '%fator%' or acao like '%aparelho%' order by id",
    )
    .fetch_all(&b.dono)
    .await
    .unwrap();
    assert_eq!(l, ["ligou_fator", "esqueceu_aparelho", "desligou_fator"]);
    // Nada do segredo nem das reservas ficou legível no banco.
    let (segredo, tudo): (Value, String) = (
        segredo,
        sqlx::query_scalar("select coalesce(string_agg(detalhe::text, ''), '') from auditoria")
            .fetch_one(&b.dono)
            .await
            .unwrap(),
    );
    assert!(!tudo.contains(segredo.as_str().unwrap()));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn tentativas_juntas_de_codigo_prendem(dono: PgPool) {
    let b = banca(dono).await;
    let (segredo, _) = liga(&b).await;
    let (_, _, p) = entra(&b, None).await;
    let r = futures_util::future::join_all((0..12).map(|i| {
        let (b, passe) = (&b, &p["passe"]);
        async move { com_codigo(b, passe, &format!("{i:06}"), false).await.0 }
    }))
    .await;
    let errados = r.iter().filter(|s| **s == S::UNPROCESSABLE_ENTITY).count();
    assert!(errados <= 4 && r.contains(&S::TOO_MANY_REQUESTS), "{r:?}");
    // Preso, nem o certo entra. E a trava continua com outro passe.
    let (_, _, p) = entra(&b, None).await;
    assert_eq!(com_codigo(&b, &p["passe"], &codigo_de(&segredo, 0), false).await.0, S::TOO_MANY_REQUESTS);
    // Passou o tempo, entra, e a conta volta ao zero.
    sqlx::query("update fatores set preso_ate = now()").execute(&b.dono).await.unwrap();
    assert_eq!(com_codigo(&b, &p["passe"], &codigo_de(&segredo, 0), false).await.0, S::OK);
    let (e, t): (i16, i16) =
        sqlx::query_as("select erros, trancas from fatores").fetch_one(&b.dono).await.unwrap();
    assert_eq!((e, t), (0, 0));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn clinica_exige_e_gerencia_zera(dono: PgPool) {
    let b = banca(dono).await;
    let g = Cargo::Gerencia;
    let regra = async |c: Value| b.pede(0, g, "PUT", "/acessos/fator", Some(c)).await;
    let (st, v) = regra(json!({ "cargos": ["Recepcao", "Gerencia"], "versao": 0 })).await;
    assert_eq!((st, &v["versao"], &v["faltam_ligar"]), (S::OK, &json!(1), &json!(2)), "{v}");
    assert_eq!(codigo(&regra(json!({ "cargos": [], "versao": 0 })).await.1), "versao_antiga");
    for c in [Cargo::Recepcao, Cargo::Profissional] {
        assert_eq!(
            b.pede(0, c, "PUT", "/acessos/fator", Some(json!({ "cargos": [], "versao": 1 }))).await.0,
            S::FORBIDDEN
        );
        assert_eq!(b.pede(0, c, "GET", "/acessos/fator", None).await.0, S::FORBIDDEN);
    }
    // Na casa ao lado ninguém exigiu nada.
    assert_eq!(b.pede(1, g, "GET", "/acessos/fator", None).await.1["cargos"], json!([]));

    // Quem ainda não tem liga antes de entrar, e ganha as reservas na hora.
    let (st, h, p) = entra(&b, None).await;
    assert_eq!((st, &p["falta"], cookies(&h).len()), (S::OK, &json!("ligar"), 0));
    assert_eq!(codigo(&com_codigo(&b, &p["passe"], "123456", false).await.2), "fator_desligado");
    let (st, _, l) =
        b.pede_cru("lumiar", None, "POST", "/entrar/ligar", Some(json!({ "passe": p["passe"] }))).await;
    assert_eq!(st, S::OK, "{l}");
    let (st, h, v) = com_codigo(&b, &p["passe"], &codigo_de(&l["segredo"], 0), true).await;
    assert_eq!((st, v["reservas"].as_array().unwrap().len()), (S::OK, 10));
    let confiavel = cookies(&h)[1].split(';').next().unwrap().to_owned();
    let c = json!({ "senha": SENHA, "codigo": v["reservas"][0] });
    let r = b.pede(0, Cargo::Recepcao, "POST", "/eu/fator/desligar", Some(c)).await;
    assert_eq!((r.0, codigo(&r.1)), (S::CONFLICT, "fator_obrigatorio"));
    let equipe = b.pede(0, g, "GET", "/equipe", None).await.1;
    let com: Vec<&Value> =
        equipe["itens"].as_array().unwrap().iter().filter(|p| p["fator"] == true).collect();
    assert_eq!((com.len(), &com[0]["cargo"]), (1, &json!("Recepcao")));

    let id = b.casas[0].pessoas[&Cargo::Recepcao].id;
    let rota = format!("/equipe/{id}/fator/zerar");
    let z = json!({ "pin": PIN, "motivo": "perdeu o celular" });
    for c in [Cargo::Recepcao, Cargo::Financeiro] {
        assert_eq!(b.pede(0, c, "POST", &rota, Some(z.clone())).await.0, S::FORBIDDEN);
    }
    assert_eq!(b.pede(1, g, "POST", &rota, Some(z.clone())).await.0, S::NOT_FOUND, "a casa ao lado");
    let minha = format!("/equipe/{}/fator/zerar", b.casas[0].pessoas[&g].id);
    assert_eq!(codigo(&b.pede(0, g, "POST", &minha, Some(z.clone())).await.1), "proprio_acesso");
    for (c, cod) in [
        (json!({ "pin": "0000", "motivo": "perdeu o celular" }), "pin_errado"),
        (json!({ "pin": PIN, "motivo": "x" }), "falta_motivo"),
    ] {
        assert_eq!(codigo(&b.pede(0, g, "POST", &rota, Some(c)).await.1), cod);
    }
    assert_eq!(b.pede(0, g, "POST", &rota, Some(z.clone())).await.0, S::NO_CONTENT);
    assert_eq!(b.pede(0, Cargo::Recepcao, "GET", "/eu", None).await.0, S::UNAUTHORIZED, "a sessão dela caiu");
    assert_eq!(entra(&b, Some(&confiavel)).await.2["falta"], "ligar", "o aparelho de confiança caiu junto");
    assert_eq!(codigo(&b.pede(0, g, "POST", &rota, Some(z)).await.1), "fator_desligado");
    let d: Value = sqlx::query_scalar("select detalhe from auditoria where acao = 'zerou_fator'")
        .fetch_one(&b.dono)
        .await
        .unwrap();
    assert_eq!(d["motivo"], "perdeu o celular");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocar_a_senha_derruba_passe_e_aparelho(dono: PgPool) {
    let b = banca(dono).await;
    let (segredo, _) = liga(&b).await;
    let (_, _, p) = entra(&b, None).await;
    let (_, h, _) = com_codigo(&b, &p["passe"], &codigo_de(&segredo, 0), true).await;
    let confiavel = cookies(&h)[1].split(';').next().unwrap().to_owned();
    let (_, _, p) = entra(&b, None).await;
    let c = json!({ "atual": SENHA, "nova": "outra senha boa" });
    assert_eq!(b.pede(0, Cargo::Recepcao, "PUT", "/eu/senha", Some(c)).await.0, S::NO_CONTENT);
    let (st, _, v) = com_codigo(&b, &p["passe"], &codigo_de(&segredo, 1), false).await;
    assert_eq!((st, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "passe_vencido"));
    let c = json!({ "email": "recepcao@lumiar.exemplo", "senha": "outra senha boa" });
    assert_eq!(b.pede_cru("lumiar", Some(&confiavel), "POST", "/entrar", Some(c)).await.2["falta"], "codigo");
    // Passe vencido por tempo também não abre.
    let (_, _, p) = entra(&b, None).await;
    assert_eq!(p["erro"]["codigo"], "entrada_errada");
}
