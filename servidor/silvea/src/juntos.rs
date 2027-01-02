//! O sistema inteiro ligado: um passo que passa por agenda, caixa e prontuário volta de uma vez, e o paciente marca
//! o próprio horário.
#![allow(clippy::unwrap_used, clippy::panic)]

use apoio::{Banca, PIN, igual};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use nucleo::{Cargo, novo_id, sessao::COOKIE};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use crate::rotas::todas;

struct Casa {
    b: Banca,
    rotas: Router,
    tipo: Uuid,
}

const V: &str = "/api/v1";

impl Casa {
    async fn nova(dono: PgPool) -> Self {
        let mut rotas = None;
        let b = Banca::nova_com(dono, |app| {
            let r = todas(app, "/nao-existe", ia::Ia::nova(None, None));
            rotas = Some(r.clone());
            r
        })
        .await;
        let (c, tipo) = (&b.casas[0], novo_id());
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, online) values ('{0}', '{tipo}', 'Consulta', 45, true); \
             insert into profissional_tipos (clinica_id, profissional_id, tipo_id) values ('{0}', '{1}', '{tipo}'); \
             insert into expedientes (clinica_id, id, profissional_id, dia, de_min, ate_min) \
               select '{0}', gen_random_uuid(), '{1}', d, 480, 1080 from generate_series(0, 6) d; \
             insert into modulos_clinica (clinica_id, modulo, estado) values ('{0}', 'agendamento_online', 'ligado')",
            c.id, c.profissional
        )))
        .execute(&b.dono)
        .await
        .unwrap();
        Self { rotas: rotas.unwrap(), b, tipo }
    }
    async fn certo(&self, c: Cargo, metodo: &str, rota: &str, corpo: Value) -> Value {
        let (st, v) =
            self.b.pede(0, c, metodo, &format!("{V}{rota}"), (!corpo.is_null()).then_some(corpo)).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        v
    }
    /// Lê a prévia e diz sim, como `apoio::volta`, com o prefixo da API.
    async fn volta(&self, c: Cargo, passo: Uuid, ida: &str) -> (StatusCode, Value) {
        let rota = format!("/passos/{passo}/{ida}");
        let p = self.certo(c, "GET", &rota, Value::Null).await;
        assert_eq!(p["pode"], json!(true), "{rota}: {p}");
        let mut sim = json!({ "versao": p["versao"] });
        if p["pede"]["motivo"] == json!(true) {
            sim["motivo"] = json!("Foi engano no balcão");
        }
        if p["pede"]["pin"] == json!(true) {
            sim["pin"] = json!(PIN);
        }
        self.b.pede(0, c, "POST", &format!("{V}{rota}"), Some(sim)).await
    }
    async fn celular(
        &self,
        segredo: &str,
        cookie: &mut String,
        rota: &str,
        corpo: Value,
    ) -> (StatusCode, Value, HeaderMap) {
        let p = Request::post(format!("{V}{rota}"))
            .header(header::HOST, "lumiar.localhost:8081")
            .header("x-link", segredo)
            .header("x-silvea", "1")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, cookie.as_str())
            .body(Body::from(corpo.to_string()))
            .unwrap();
        let r = self.rotas.clone().oneshot(p).await.unwrap();
        let (st, h) = (r.status(), r.headers().clone());
        if let Some(k) = h.get(header::SET_COOKIE) {
            k.to_str().unwrap().split(';').next().unwrap().clone_into(cookie);
        }
        (
            st,
            serde_json::from_slice(&to_bytes(r.into_body(), 1 << 20).await.unwrap()).unwrap_or(Value::Null),
            h,
        )
    }
    async fn hoje_e(&self) -> String {
        sqlx::query_scalar("select to_char(now() at time zone 'America/Sao_Paulo', 'YYYY-MM-DD')")
            .fetch_one(&self.b.dono)
            .await
            .unwrap()
    }
    /// Um horário de hoje, já com a pessoa.
    async fn hoje(&self) -> String {
        let id = novo_id();
        let c = &self.b.casas[0];
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, situacao, encaixe, criado_por) \
             values ($1, $2, $3, $4, $5, now(), now() + interval '45 minutes', 'confirmado', true, $2)",
        )
        .bind(c.id).bind(id).bind(c.paciente).bind(c.profissional).bind(self.tipo)
        .execute(&self.b.dono).await.unwrap();
        id.to_string()
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chegada_com_pagamento_e_atendimento_volta_de_uma_vez(dono: PgPool) {
    use Cargo::{Gerencia, Profissional, Recepcao};
    let k = Casa::nova(dono).await;
    let c = k.hoje().await;
    let antes = k.b.foto(0).await;
    k.certo(
        Recepcao,
        "POST",
        &format!("/agenda/compromissos/{c}/situacao"),
        json!({ "versao": 1, "para": "chegou" }),
    )
    .await;
    let chegou = k.b.passo(0).await;
    // A chamada na televisão também volta, sozinha ou com a chegada.
    let chama = json!({ "compromisso_id": c });
    k.certo(Recepcao, "POST", "/chamadas", chama.clone()).await;
    let chamou = k.b.passo(0).await;
    let rota = format!("/passos/{chamou}/desfazer");
    let v = k.certo(Recepcao, "GET", &rota, Value::Null).await;
    k.certo(Recepcao, "POST", &rota, json!({ "versao": v["versao"] })).await;
    let l = k.certo(Recepcao, "GET", "/chamadas", Value::Null).await;
    assert_eq!(l["itens"], json!([]), "saiu da televisão");
    sqlx::query("update chamadas set quando = quando - interval '1 minute'")
        .execute(&k.b.dono)
        .await
        .unwrap();
    k.certo(Recepcao, "POST", "/chamadas", chama).await;
    let paga = json!({ "tipo": "entrada", "descricao": "Consulta", "categoria": "consultas", "valor": 30000,
        "vence_em": k.hoje_e().await, "forma": "pix", "paciente_id": k.b.casas[0].paciente, "compromisso_id": c });
    let l = k.certo(Gerencia, "POST", "/caixa", paga).await;
    let id = l["itens"][0]["id"].as_str().or(l["id"].as_str()).unwrap_or_else(|| panic!("{l}")).to_owned();
    k.certo(Gerencia, "POST", &format!("/caixa/{id}/confirmar"), json!({ "versao": 1, "forma": "pix" }))
        .await;
    let a = k.certo(Profissional, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;

    let rota = format!("{V}/passos/{chegou}/desfazer");
    let v = k.b.pede(0, Gerencia, "GET", &rota, None).await.1;
    assert_eq!(v["pode"], true, "{v}");
    let junto = v["junto"].as_array().unwrap();
    assert!(junto.iter().any(|j| j["obrigatorio"] == true), "o atendimento aberto vai junto: {v}");
    let ids: Vec<&Value> = junto.iter().filter(|j| j["obrigatorio"] == false).map(|j| &j["id"]).collect();
    assert!(!ids.is_empty(), "o dinheiro aparece para escolher: {v}");
    let sim =
        json!({ "versao": v["versao"], "junto": ids, "motivo": "Era outra pessoa no balcão", "pin": PIN });
    let (st, r) = k.b.pede(0, Gerencia, "POST", &rota, Some(sim)).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    igual(&antes, &k.b.foto(0).await, "tudo de uma vez");
    assert_eq!(
        k.b.pede(0, Profissional, "GET", &format!("{V}/atendimentos/{}", a["id"].as_str().unwrap()), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    // E refaz, de uma vez também.
    let desfez = r["passo"].clone();
    let (st, r) = k.b.volta(0, Gerencia, chegou, "refazer").await;
    let (st, r) = if st == StatusCode::NOT_FOUND {
        k.b.pede(0, Gerencia, "GET", &format!("{V}/passos/{chegou}/refazer"), None).await
    } else {
        (st, r)
    };
    assert_eq!((st, &r["pode"]), (StatusCode::OK, &json!(true)), "{desfez} {r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn finalizar_gasta_a_sessao_do_pacote_e_desfazer_devolve(dono: PgPool) {
    use Cargo::Recepcao;
    let k = Casa::nova(dono).await;
    let casa = &k.b.casas[0];
    sqlx::query(
        "insert into pacotes (clinica_id, id, paciente_id, nome, total, preco, vendido_em, criado_por) \
         select $1, $2, $3, 'Cinco sessões', 5, 50000, (now() at time zone 'America/Sao_Paulo')::date - 1, $4",
    )
    .bind(casa.id)
    .bind(novo_id())
    .bind(casa.paciente)
    .bind(casa.pessoas[&Recepcao].id)
    .execute(&k.b.dono)
    .await
    .unwrap();
    let usos = async || -> i64 {
        sqlx::query_scalar("select count(*) from pacote_usos where vale").fetch_one(&k.b.dono).await.unwrap()
    };
    let c = k.hoje().await;
    for (versao, para) in [(1, "chegou"), (2, "atendimento")] {
        k.certo(
            Recepcao,
            "POST",
            &format!("/agenda/compromissos/{c}/situacao"),
            json!({ "versao": versao, "para": para }),
        )
        .await;
    }
    k.certo(
        Recepcao,
        "POST",
        &format!("/agenda/compromissos/{c}/situacao"),
        json!({ "versao": 3, "para": "finalizado" }),
    )
    .await;
    assert_eq!(usos().await, 1);
    let passo = k.b.passo(0).await;
    let r = k.volta(Recepcao, passo, "desfazer").await;
    assert!(r.0.is_success(), "{r:?}");
    assert_eq!(usos().await, 0);
    let r = k.volta(Recepcao, passo, "refazer").await;
    assert!(r.0.is_success(), "{r:?}");
    assert_eq!(usos().await, 1, "refeito, gasta uma só");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn chegada_com_texto_no_prontuario_nao_volta_por_baixo(dono: PgPool) {
    use Cargo::{Gerencia, Profissional, Recepcao};
    let k = Casa::nova(dono).await;
    let c = k.hoje().await;
    k.certo(
        Recepcao,
        "POST",
        &format!("/agenda/compromissos/{c}/situacao"),
        json!({ "versao": 1, "para": "chegou" }),
    )
    .await;
    let chegou = k.b.passo(0).await;
    let a = k.certo(Profissional, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    let r = format!("/atendimentos/{}/rascunho", a["id"].as_str().unwrap());
    k.certo(Profissional, "PUT", &r, json!({ "versao": 1, "texto": "Dor lombar" })).await;
    let v = k.certo(Gerencia, "GET", &format!("/passos/{chegou}/desfazer"), Value::Null).await;
    assert_eq!((&v["pode"], &v["no_lugar"]["acao"]), (&json!(false), &json!("mover_atendimento")), "{v}");
    assert!(!v.to_string().contains("lombar"));
    // A recepção não leva o atendimento de quem atende.
    let v = k.certo(Recepcao, "GET", &format!("/passos/{chegou}/desfazer"), Value::Null).await;
    assert_eq!(v["pode"], false, "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn paciente_marca_pelo_link_e_a_recepcao_desfaz(dono: PgPool) {
    use Cargo::Recepcao;
    let k = Casa::nova(dono).await;
    let casa = &k.b.casas[0];
    sqlx::query("update pacientes set nascimento = '1968-03-14'").execute(&k.b.dono).await.unwrap();
    let antes = k.b.foto(0).await;
    let l = k
        .certo(Recepcao, "POST", "/links", json!({ "assunto": "agendar", "assunto_id": casa.paciente }))
        .await;
    let segredo = l["url"].as_str().unwrap().split_once('#').unwrap().1.to_owned();
    let mut cookie = String::new();
    let (st, v, _) =
        k.celular(&segredo, &mut cookie, "/p/vagas", json!({ "tipo_id": k.tipo, "de": "2031-01-01" })).await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "sem a data, nada: {v}");
    let (st, v, _) =
        k.celular(&segredo, &mut cookie, "/p/abrir", json!({ "nascimento": "1968-03-14" })).await;
    assert_eq!((st, &v["agendar"]["tipos"][0]["nome"]), (StatusCode::OK, &json!("Consulta")), "{v}");

    // No fuso da clínica: à noite, o amanhã de Londres já é daqui a dois dias.
    let amanha: String = sqlx::query_scalar(
        "select to_char((now() + interval '1 day') at time zone 'America/Sao_Paulo', 'YYYY-MM-DD')",
    )
    .fetch_one(&k.b.dono)
    .await
    .unwrap();
    let semana_passada: String = sqlx::query_scalar("select to_char($1::date - 8, 'YYYY-MM-DD')")
        .bind(&amanha)
        .fetch_one(&k.b.dono)
        .await
        .unwrap();
    let (st, v, _) =
        k.celular(&segredo, &mut cookie, "/p/vagas", json!({ "tipo_id": k.tipo, "de": amanha })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let vagas = v["itens"].as_array().unwrap().clone();
    assert!(vagas.len() > 10);
    // A semana passada não tem vaga, e o prazo inteiro cabe num pedido só. Mais que isso, não.
    let da_semana_passada = |dias: i32| json!({ "tipo_id": k.tipo, "de": semana_passada, "dias": dias });
    let (_, v, _) = k.celular(&segredo, &mut cookie, "/p/vagas", da_semana_passada(7)).await;
    assert_eq!(v["itens"], json!([]));
    let (st, v, _) = k.celular(&segredo, &mut cookie, "/p/vagas", da_semana_passada(60)).await;
    assert_eq!((st, v["itens"].as_array().unwrap().len()), (StatusCode::OK, 60), "{v}");
    for torto in [0, 61] {
        let (st, v, _) = k.celular(&segredo, &mut cookie, "/p/vagas", da_semana_passada(torto)).await;
        assert_eq!(
            (st, &v["erro"]["codigo"]),
            (StatusCode::UNPROCESSABLE_ENTITY, &json!("periodo_invalido"))
        );
    }
    let pede = |id: Uuid, inicio: &Value| json!({ "id": id, "tipo_id": k.tipo, "profissional_id": casa.profissional, "inicio": inicio });
    let id = novo_id();
    let (st, v, h) = k.celular(&segredo, &mut cookie, "/p/agendar", pede(id, &vagas[0]["inicio"])).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    assert_eq!(h[header::CACHE_CONTROL], "no-store");
    // Amanhã é logo: quem marca já diz que vem. A agenda mostra que foi a própria pessoa.
    let na_agenda = format!("/agenda/compromissos/{id}");
    let c = k.certo(Recepcao, "GET", &na_agenda, Value::Null).await;
    assert_eq!(
        (&v["situacao"], &c["situacao"], &c["marcou_sozinho"]),
        (&json!("confirmado"), &json!("confirmado"), &json!(true)),
        "{c}"
    );
    // De novo é o mesmo; o mesmo lugar com outro id, não; fora da lista, também não.
    assert_eq!(k.celular(&segredo, &mut cookie, "/p/agendar", pede(id, &vagas[0]["inicio"])).await.1, v);
    let (st, e, _) =
        k.celular(&segredo, &mut cookie, "/p/agendar", pede(novo_id(), &vagas[0]["inicio"])).await;
    assert_eq!((st, &e["erro"]["codigo"]), (StatusCode::CONFLICT, &json!("horario_ocupado")));
    let torto = json!(format!("{amanha}T03:07:00Z"));
    assert_eq!(
        k.celular(&segredo, &mut cookie, "/p/agendar", pede(novo_id(), &torto)).await.0,
        StatusCode::CONFLICT
    );

    let passo = k.b.passo(0).await;
    // Ninguém da equipe fez: no dia, volta quem cuida da agenda. Depois, só a gerência.
    let rota = format!("/passos/{passo}/desfazer");
    let v = k.certo(Recepcao, "GET", &rota, Value::Null).await;
    assert_eq!((&v["pode"], &v["pede"]["motivo"]), (&json!(true), &json!(true)), "{v}");
    let sim = json!({ "versao": v["versao"], "motivo": "Doutora viaja nesse dia" });
    k.certo(Recepcao, "POST", &rota, sim).await;
    igual(&antes, &k.b.foto(0).await, "horário do paciente");

    // Dois horários de uma vez é o limite, mesmo com três toques juntos.
    let l = [1, 2, 3].map(|i| pede(novo_id(), &vagas[i]["inicio"]));
    let mut c = [cookie.clone(), cookie.clone(), cookie.clone()];
    let [c0, c1, c2] = &mut c;
    let [a, b, d] = l;
    let r = tokio::join!(
        k.celular(&segredo, c0, "/p/agendar", a),
        k.celular(&segredo, c1, "/p/agendar", b),
        k.celular(&segredo, c2, "/p/agendar", d)
    );
    let certos = [r.0.0, r.1.0, r.2.0].iter().filter(|s| **s == StatusCode::CREATED).count();
    assert_eq!(certos, 2);

    // Pelo mesmo link ela desmarca um dos dela, e a vez de marcar volta. Horário que não é dela não existe.
    let um: Uuid = sqlx::query_scalar(
        "select id from compromissos where paciente_id = $1 and situacao in ('marcado', 'confirmado') and inicio > now() limit 1",
    )
    .bind(casa.paciente)
    .fetch_one(&k.b.dono)
    .await
    .unwrap();
    let nao = |id: Option<Uuid>| json!({ "resposta": "nao_vou", "compromisso_id": id });
    assert_eq!(k.celular(&segredo, &mut cookie, "/p/presenca", nao(None)).await.0, StatusCode::NOT_FOUND);
    let (_, v, _) = k.celular(&segredo, &mut cookie, "/p/presenca", nao(Some(novo_id()))).await;
    assert_eq!(v["erro"]["codigo"], "link_fechado");
    let (st, v, _) = k.celular(&segredo, &mut cookie, "/p/presenca", nao(Some(um))).await;
    assert_eq!(
        (st, &v["situacao"], &v["pode_voltar"]),
        (StatusCode::OK, &json!("cancelado"), &json!(true)),
        "{v}"
    );
    let (st, v, _) =
        k.celular(&segredo, &mut cookie, "/p/agendar", pede(novo_id(), &vagas[5]["inicio"])).await;
    assert_eq!(st, StatusCode::CREATED, "{v}");

    // Mais longe, falta confirmar. Quem confirma depois não apaga quem marcou.
    let longe: String = sqlx::query_scalar("select to_char(now() + interval '9 days', 'YYYY-MM-DD')")
        .fetch_one(&k.b.dono)
        .await
        .unwrap();
    sqlx::query("update compromissos set situacao = 'cancelado'").execute(&k.b.dono).await.unwrap();
    let (_, v, _) =
        k.celular(&segredo, &mut cookie, "/p/vagas", json!({ "tipo_id": k.tipo, "de": longe })).await;
    let id = novo_id();
    let (_, v, _) = k.celular(&segredo, &mut cookie, "/p/agendar", pede(id, &v["itens"][0]["inicio"])).await;
    assert_eq!(v["situacao"], "marcado", "{v}");
    let r = format!("/agenda/compromissos/{id}/situacao");
    let c = k.certo(Recepcao, "POST", &r, json!({ "versao": 1, "para": "confirmado" })).await;
    assert_eq!((&c["marcou_sozinho"], &c["pelo_celular"]), (&json!(true), &Value::Null), "{c}");

    sqlx::query("update modulos_clinica set estado = 'desligado'").execute(&k.b.dono).await.unwrap();
    k.b.app.esquece_modulos(casa.id).await;
    let (st, ..) =
        k.celular(&segredo, &mut cookie, "/p/vagas", json!({ "tipo_id": k.tipo, "de": amanha })).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cancelar_devolver_e_voltar_contam_a_mesma_historia(dono: PgPool) {
    use Cargo::{Enfermagem, Gerencia, Recepcao};
    let k = Casa::nova(dono).await;
    let c = k.hoje().await;
    let situacao = format!("/agenda/compromissos/{c}/situacao");
    k.certo(Recepcao, "POST", &situacao, json!({ "versao": 1, "para": "chegou" })).await;
    let pago =
        json!({ "id": novo_id(), "valor": 30000, "descricao": "Consulta", "forma": "pix", "vistos": 0 });
    let l = k.certo(Recepcao, "POST", &format!("/balcao/{c}"), pago).await;
    let recebeu = k.b.passo(0).await;
    let caixa = json!("R$ 300,00 já recebido por esta visita continua no caixa.");

    // Voltar a chegada pela situação, sem passo, diz do dinheiro. Quem não cuida dele não vê quanto.
    let v = k.certo(Recepcao, "POST", &situacao, json!({ "versao": 2, "para": "confirmado" })).await;
    assert_eq!((&v["situacao"], &v["fica"]), (&json!("confirmado"), &json!([caixa])), "{v}");
    let v = k.certo(Recepcao, "POST", &situacao, json!({ "versao": 3, "para": "chegou" })).await;
    assert_eq!(v["fica"], Value::Null, "para a frente não há o que dizer: {v}");
    let v = k.certo(Enfermagem, "POST", &situacao, json!({ "versao": 4, "para": "confirmado" })).await;
    assert_eq!(v["fica"][0], "O dinheiro já recebido por esta visita continua no caixa.", "{v}");
    let antes = k.b.foto(0).await;

    let cancela = |versao: i32| json!({ "versao": versao, "para": "cancelado", "motivo": "Pessoa desistiu" });
    let v = k.certo(Recepcao, "POST", &situacao, cancela(5)).await;
    assert_eq!(v["fica"], json!([caixa]), "{v}");
    let cancelou = k.b.passo(0).await;
    let volta = format!("/passos/{cancelou}/desfazer");
    let v = k.certo(Gerencia, "GET", &volta, Value::Null).await;
    assert_eq!((&v["pode"], &v["fica"]), (&json!(true), &json!([caixa])), "{v}");

    // Devolvido de verdade: a volta do cancelamento não busca o dinheiro.
    let l = l["id"].as_str().unwrap();
    let devolver = format!("/caixa/{l}/devolver");
    let v = k.certo(Gerencia, "GET", &devolver, Value::Null).await;
    let corpo = json!({ "versao": v["pagamento"]["versao"], "forma": "pix", "motivo": "Pessoa desistiu", "pin": PIN });
    k.certo(Gerencia, "POST", &devolver, corpo).await;
    let devolveu = k.b.passo(0).await;
    let b = k.certo(Recepcao, "GET", &format!("/balcao/{c}"), Value::Null).await;
    assert_eq!(
        (&b["recebidas"][0]["devolvido"], &b["recebidas"][0]["daqui"]),
        (&json!(30000), &json!(true)),
        "{b}"
    );
    let v = k.certo(Gerencia, "GET", &volta, Value::Null).await;
    assert_eq!(
        v["fica"],
        json!(["A devolução de R$ 300,00 continua valendo. Se a pessoa pagar de novo, receba de novo."]),
        "{v}"
    );
    assert_eq!(k.volta(Gerencia, cancelou, "desfazer").await.0, StatusCode::OK);
    // O dinheiro ficou, afinal: a devolução também volta, e tudo está como antes.
    let (st, v) = k.volta(Gerencia, devolveu, "desfazer").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    igual(&antes, &k.b.foto(0).await, "cancelou, devolveu e voltou");

    // O outro caminho: o recebimento foi desfeito, em vez de devolvido.
    k.certo(Recepcao, "POST", &situacao, cancela(7)).await;
    let cancelou = k.b.passo(0).await;
    let (st, v) = k.volta(Gerencia, recebeu, "desfazer").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let v = k.certo(Gerencia, "GET", &format!("/passos/{cancelou}/desfazer"), Value::Null).await;
    assert_eq!(
        v["fica"],
        json!(["O recebimento de R$ 300,00 continua desfeito. Se o dinheiro ficou na clínica, refaça."]),
        "{v}"
    );
    assert_eq!(k.volta(Gerencia, cancelou, "desfazer").await.0, StatusCode::OK);
    let (st, v) = k.volta(Gerencia, recebeu, "refazer").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    igual(&antes, &k.b.foto(0).await, "cancelou, desfez o recebimento e voltou");
}

/// Desfazer o cadastro barra no que veio depois. O que veio depois é do prontuário, e a recepção não o lê.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn previa_da_recepcao_nao_conta_o_que_e_de_saude(dono: PgPool) {
    let casa = Casa::nova(dono).await;
    let novo = json!({ "nome": "Raul Pimenta", "telefone": "11988887777" });
    let p = casa.certo(Cargo::Recepcao, "POST", "/pacientes", novo).await;
    let cadastrou = casa.b.passo(0).await;
    let rota = format!("/pacientes/{}/alergias", p["id"].as_str().unwrap());
    casa.certo(Cargo::Profissional, "POST", &format!("{rota}/nenhuma"), Value::Null).await;
    casa.certo(Cargo::Profissional, "POST", &rota, json!({ "substancia": "Dipirona", "gravidade": "leve" }))
        .await;

    let v = casa.certo(Cargo::Recepcao, "GET", &format!("/passos/{cadastrou}/desfazer"), Value::Null).await;
    assert_eq!((&v["pode"], &v["volta"]), (&json!(false), &json!([])), "{v}");
    assert!(v["por_que_nao"].as_str().unwrap().contains("Registro no prontuário"), "{v}");
    assert!(!v.to_string().to_lowercase().contains("alergia"), "{v}");
}

/// O CPF de quem atende sem CNPJ só fica guardado: não aparece fora da ficha, não serve à nota, e volta sem dizer o número.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn cpf_da_clinica_so_fica_guardado(dono: PgPool) {
    use Cargo::{Gerencia, Recepcao};
    let k = Casa::nova(dono).await;
    let m = json!({ "versao": 1, "telefone": "11900000100" });
    k.certo(Gerencia, "PATCH", "/clinica/dados", m).await;
    let poe = json!({ "versao": 2, "cpf": "529.982.247-25" });
    k.certo(Gerencia, "PATCH", "/clinica/dados", poe).await;
    let pos = k.b.passo(0).await;

    let publica = k.b.pede_com("lumiar", None, "GET", &format!("{V}/clinica"), None).await.1;
    let eu = k.certo(Gerencia, "GET", "/eu", Value::Null).await;
    let nota = k.certo(Gerencia, "GET", "/notas/configuracao", Value::Null).await;
    for v in [&publica, &eu, &nota] {
        assert!(v.is_object() && !v.to_string().contains("52998224725"), "{v}");
    }
    assert!(nota["falta"].as_array().unwrap().iter().any(|f| f["o_que"] == "cnpj"), "{nota}");

    let previa = format!("/passos/{pos}/desfazer");
    let v = k.certo(Gerencia, "GET", &previa, Value::Null).await;
    assert_eq!(v["volta"], json!(["O CPF da clínica volta ao de antes."]), "{v}");
    assert!(!v.to_string().contains("52998224725"), "{v}");
    let v = k.b.pede(0, Recepcao, "GET", &format!("{V}{previa}"), None).await.1;
    assert!(v["pode"] != json!(true) && !v.to_string().contains("52998224725"), "{v}");

    let cpf = async || k.certo(Gerencia, "GET", "/clinica/dados", Value::Null).await["cpf"].clone();
    assert_eq!(k.volta(Gerencia, pos, "desfazer").await.0, StatusCode::OK);
    assert_eq!(cpf().await, Value::Null);
    assert_eq!(k.volta(Gerencia, pos, "refazer").await.0, StatusCode::OK);
    assert_eq!(cpf().await, "52998224725");

    // Com o endereço junto, a prévia fala dos dois.
    let versao = k.certo(Gerencia, "GET", "/clinica/dados", Value::Null).await["versao"].clone();
    let m =
        json!({ "versao": versao, "cpf": "", "rua": "Rua das Acácias", "cidade": "São Paulo", "uf": "SP" });
    k.certo(Gerencia, "PATCH", "/clinica/dados", m).await;
    let v = k.certo(Gerencia, "GET", &format!("/passos/{}/desfazer", k.b.passo(0).await), Value::Null).await;
    assert!(
        v["volta"][0]
            .as_str()
            .unwrap()
            .starts_with("O CPF e os outros dados da clínica voltam a ser como eram. Rua:"),
        "{v}"
    );
    // O número não sai na prévia, na lista do Desfazer nem no Histórico, com ou sem ponto.
    let lista = k.certo(Gerencia, "GET", "/passos?todos=true", Value::Null).await;
    let historico = k.certo(Gerencia, "GET", "/auditoria", Value::Null).await;
    for v in [&v, &lista, &historico] {
        let t = v.to_string();
        assert!(t.contains("Rua") && !t.contains("52998224725") && !t.contains("529.982.247-25"), "{t}");
    }
}

/// A regra que não se discute: com o plano estourado em tudo, a consulta acontece do começo ao fim.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn plano_no_fim_nao_para_a_consulta(dono: PgPool) {
    use Cargo::{Gerencia, Profissional, Recepcao};
    let k = Casa::nova(dono).await;
    let casa = &k.b.casas[0];
    sqlx::query(
        "insert into limites_clinica (clinica_id, limites) select $1, jsonb_object_agg(r, \
           '{\"teto\": 0, \"ate\": null, \"motivo\": \"Prova do limite\"}'::jsonb) from unnest(limites_que_existem()) r",
    )
    .bind(casa.id)
    .execute(&k.b.dono)
    .await
    .unwrap();
    sqlx::raw_sql(
        "insert into medicamentos (id, nome, busca, unidade, tipo, substancias) values \
         ('00000000-0000-0000-0000-000000000002', 'Paracetamol 500 mg', 'paracetamol 500 mg', 'comprimido', 'simples', '{paracetamol}')",
    )
    .execute(&k.b.dono)
    .await
    .unwrap();
    // O teto está mesmo no fim: mais um acesso não entra.
    let mais = json!({ "id": novo_id(), "nome": "Ana Dias", "email": "ana@x.exemplo", "cargo": "Recepcao",
        "senha": "uma frase comprida e boa" });
    let (st, e) = k.b.pede(0, Gerencia, "POST", &format!("{V}/equipe"), Some(mais)).await;
    assert_eq!((st, &e["erro"]["codigo"]), (StatusCode::CONFLICT, &json!("limite_do_plano")));

    // Chega, é atendida, lida, medicada, assinada e cobrada.
    let c = k.hoje().await;
    let chegou = json!({ "versao": 1, "para": "chegou" });
    k.certo(Recepcao, "POST", &format!("/agenda/compromissos/{c}/situacao"), chegou).await;
    let a = k.certo(Profissional, "POST", "/atendimentos", json!({ "compromisso_id": c })).await;
    let rota = format!("/atendimentos/{}", a["id"].as_str().unwrap());
    k.certo(Profissional, "PUT", &format!("{rota}/rascunho"), json!({ "versao": 1, "texto": "Dor lombar." }))
        .await;
    k.certo(Profissional, "GET", &rota, Value::Null).await;
    k.certo(Profissional, "GET", &format!("/pacientes/{}/linha", casa.paciente), Value::Null).await;
    let item = json!({ "medicamento_id": "00000000-0000-0000-0000-000000000002", "dose": 1, "vezes": 3, "dias": 5,
        "quantidade": 15 });
    let x = k
        .certo(
            Profissional,
            "POST",
            "/receitas",
            json!({ "paciente_id": casa.paciente, "atendimento_id": a["id"], "itens": [item] }),
        )
        .await;
    let assina = json!({ "versao": x["versao"], "pin": PIN });
    let x = k
        .certo(Profissional, "POST", &format!("/receitas/{}/assinar", x["id"].as_str().unwrap()), assina)
        .await;
    assert_eq!(x["situacao"], "assinada");
    k.certo(Profissional, "POST", &format!("{rota}/encerrar"), json!({ "versao": 2, "pin": PIN })).await;
    let paga = json!({ "tipo": "entrada", "descricao": "Consulta", "categoria": "consultas", "valor": 30000,
        "vence_em": k.hoje_e().await, "forma": "pix", "paciente_id": casa.paciente, "compromisso_id": c });
    let l = k.certo(Gerencia, "POST", "/caixa", paga).await;
    let id = l["itens"][0]["id"].as_str().or(l["id"].as_str()).unwrap().to_owned();
    k.certo(Gerencia, "POST", &format!("/caixa/{id}/confirmar"), json!({ "versao": 1, "forma": "pix" }))
        .await;
}

/// O que outro programa abre, com o sistema inteiro em volta: sem sessão e sem `x-silvea`.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_e_de_fora_entra_so_pela_porta_dele(dono: PgPool) {
    let k = Casa::nova(dono).await;
    let casa = k.b.casas[0].id;
    sqlx::query("insert into modulos_clinica (clinica_id, modulo, estado) values ($1, 'api', 'ligado')")
        .bind(casa)
        .execute(&k.b.dono)
        .await
        .unwrap();
    k.b.app.esquece_modulos(casa).await;
    let abre = async |host: &str, rota: &str, chave: Option<&str>| {
        let mut p = Request::get(rota).header(header::HOST, host);
        if let Some(c) = chave {
            p = p.header(header::AUTHORIZATION, format!("Bearer {c}"));
        }
        let r = k.rotas.clone().oneshot(p.body(Body::empty()).unwrap()).await.unwrap();
        let (st, h) = (r.status(), r.headers().clone());
        (st, h, String::from_utf8_lossy(&to_bytes(r.into_body(), 1 << 21).await.unwrap()).into_owned())
    };
    const CASA: &str = "lumiar.localhost:8081";
    let politica = |h: &HeaderMap| h["cross-origin-resource-policy"].to_str().unwrap().to_owned();
    // Só o botão roda no site dos outros. O resto continua fechado.
    let (st, h, _) = abre(CASA, "/botao.js", None).await;
    assert_eq!((st, politica(&h).as_str()), (StatusCode::OK, "cross-origin"));
    let (_, h, _) = abre(CASA, "/marcar", None).await;
    assert_eq!(politica(&h), "same-origin");
    assert!(!h[header::CONTENT_SECURITY_POLICY].to_str().unwrap().contains("unsafe-eval"));

    // Os horários da API são os mesmos do link do paciente.
    let nova =
        json!({ "nome": "Robô do site", "alcance": ["agenda.ler", "agenda.marcar"], "dias": 30, "pin": PIN });
    let v = k.certo(Cargo::Gerencia, "POST", "/ligacoes/chaves", nova).await;
    let chave = v["chave"].as_str().unwrap();
    let (de, ate): (String, String) =
        sqlx::query_as("select (current_date + 1)::text, (current_date + 7)::text")
            .fetch_one(&k.b.dono)
            .await
            .unwrap();
    let rota = format!("{V}/aberta/horarios?tipo_id={}&de={de}&ate={ate}", k.tipo);
    let (st, _, t) = abre(CASA, &rota, Some(chave)).await;
    assert_eq!(st, StatusCode::OK, "{t}");
    assert!(serde_json::from_str::<Value>(&t).unwrap()["itens"].as_array().unwrap().len() > 10, "{t}");
    // A chave não abre a tela, e o endereço do painel não atende chave.
    assert_eq!(abre(CASA, &format!("{V}/pacientes"), Some(chave)).await.0, StatusCode::UNAUTHORIZED);
    assert!(!abre("painel.localhost:8081", &rota, Some(chave)).await.0.is_success());
    assert!(!abre("painel.localhost:8081", "/marcar", None).await.2.contains("<form"));
}

/// O que a recepção e a gerência veem da consulta que começou sem horário marcado.
impl Casa {
    /// Abre pela ficha, escreve, encerra com `mais` no pedido e devolve o atendimento como ficou.
    async fn atende_sem_horario(&self, mais: Value) -> Value {
        let a = self.abre_pela_ficha().await;
        self.encerra(&a, mais).await
    }
    async fn abre_pela_ficha(&self) -> String {
        let corpo = json!({ "paciente_id": self.b.casas[0].paciente });
        let a = self.certo(Cargo::Profissional, "POST", "/atendimentos", corpo).await;
        a["id"].as_str().unwrap().to_owned()
    }
    async fn encerra(&self, a: &str, mais: Value) -> Value {
        let (st, v) = self.tenta_encerrar(a, mais).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        self.certo(Cargo::Profissional, "GET", &format!("/atendimentos/{a}"), Value::Null).await
    }
    async fn tenta_encerrar(&self, a: &str, mais: Value) -> (StatusCode, Value) {
        let rota = format!("/atendimentos/{a}");
        let v = self.certo(Cargo::Profissional, "GET", &rota, Value::Null).await["versao"].clone();
        let r = json!({ "versao": v, "texto": "Dor de garganta. Repouso." });
        let r = self.certo(Cargo::Profissional, "PUT", &format!("{rota}/rascunho"), r).await;
        let mut corpo = json!({ "versao": r["versao"], "pin": PIN });
        corpo.as_object_mut().unwrap().extend(mais.as_object().cloned().unwrap_or_default());
        self.b.pede(0, Cargo::Profissional, "POST", &format!("{V}{rota}/encerrar"), Some(corpo)).await
    }
    /// Marcados, atendidos e cancelados de hoje, no relatório.
    async fn do_dia(&self) -> [i64; 3] {
        let h = self.hoje_e().await;
        let r = self
            .certo(Cargo::Gerencia, "GET", &format!("/relatorios/atendimentos?de={h}&ate={h}"), Value::Null)
            .await;
        [1, 2, 5].map(|i| r["total"][i].as_i64().unwrap_or(0))
    }
    /// Quantos e quanto a recepção vê em Falta receber.
    async fn falta_receber(&self) -> (i64, i64) {
        let v = self.certo(Cargo::Recepcao, "GET", "/balcao/sem-conta", Value::Null).await;
        (v["n"].as_i64().unwrap(), v["soma"].as_i64().unwrap())
    }
    /// O que a tela pergunta antes do PIN: os nomes, e o que a recepção marcou no meio.
    async fn servicos(&self, a: &str) -> (Vec<String>, Value) {
        let v =
            self.certo(Cargo::Profissional, "GET", &format!("/atendimentos/{a}/servicos"), Value::Null).await;
        let nomes = v["itens"].as_array().unwrap().iter().map(|x| x["nome"].as_str().unwrap().to_owned());
        (nomes.collect(), v["marcado"].clone())
    }
    async fn sql(&self, sql: &'static str) {
        sqlx::raw_sql(sql).execute(&self.b.dono).await.unwrap();
        self.b.app.esquece(self.b.casas[0].id).await;
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn consulta_sem_horario_conta_no_dia_e_falta_receber(dono: PgPool) {
    let k = Casa::nova(dono).await;
    k.sql("update tipos_atendimento set preco = 35000").await;
    let a = k.abre_pela_ficha().await;
    // Dois toques abrem uma consulta só, e enquanto ela anda ninguém cobra.
    assert_eq!(a, k.abre_pela_ficha().await);
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([0, 0, 0], (0, 0)));
    let v = k.encerra(&a, json!({})).await;
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([1, 1, 0], (1, 35_000)));
    // A recepção vê na agenda de hoje, com a hora em que a consulta começou.
    let h = k.hoje_e().await;
    let g = k.certo(Cargo::Recepcao, "GET", &format!("/agenda?de={h}&ate={h}"), Value::Null).await;
    let c = &g["compromissos"][0];
    assert_eq!(g["compromissos"].as_array().unwrap().len(), 1, "{g}");
    assert_eq!(
        (&c["id"], &c["situacao"], &c["encaixe"], &c["inicio"], &c["tipo_id"]),
        (&v["compromisso_id"], &json!("finalizado"), &json!(true), &v["comecou_em"], &json!(k.tipo))
    );
    // A clínica ao lado não ganha nada.
    let (_, v) = k.b.pede(1, Cargo::Recepcao, "GET", &format!("{V}/balcao/sem-conta"), None).await;
    assert_eq!(v["n"], 0);

    // Voltou no mesmo dia: a Silvea pergunta, e a segunda consulta conta de novo, em outro horário.
    let corpo = json!({ "paciente_id": k.b.casas[0].paciente, "pergunta": true });
    let (st, v) = k.b.pede(0, Cargo::Profissional, "POST", &format!("{V}/atendimentos"), Some(corpo)).await;
    assert_eq!((st, v["erro"]["codigo"].as_str()), (StatusCode::CONFLICT, Some("ja_atendeu_hoje")), "{v}");
    k.atende_sem_horario(json!({})).await;
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([2, 2, 0], (2, 70_000)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_tem_horario_conta_uma_vez_so(dono: PgPool) {
    let k = Casa::nova(dono).await;
    k.sql("update tipos_atendimento set preco = 35000").await;
    let c = k.hoje().await;
    let v = k.atende_sem_horario(json!({})).await;
    assert_eq!(v["compromisso_id"], json!(c), "a ficha acha o horário de hoje");
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([1, 1, 0], (1, 35_000)));

    // Começou sem horário, e a recepção marcou enquanto a pessoa estava na sala.
    let a = k.abre_pela_ficha().await;
    let c = k.hoje().await;
    let v = k.encerra(&a, json!({})).await;
    assert_eq!(v["compromisso_id"], json!(c));
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([2, 2, 0], (2, 70_000)));

    // Marcou para mais tarde: é outra visita, e continua esperando.
    let a = k.abre_pela_ficha().await;
    let tarde = k.hoje().await;
    k.sql("update compromissos set inicio = inicio + interval '1 hour', fim = fim + interval '1 hour' where situacao = 'confirmado'").await;
    let v = k.encerra(&a, json!({})).await;
    assert_ne!(v["compromisso_id"], json!(tarde));
    let s: String = sqlx::query_scalar("select situacao from compromissos where id = $1::uuid")
        .bind(&tarde)
        .fetch_one(&k.b.dono)
        .await
        .unwrap();
    assert_eq!(s, "confirmado");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn limite_de_encaixe_e_bloqueio_nao_seguram_quem_ja_foi_atendido(dono: PgPool) {
    let k = Casa::nova(dono).await;
    k.sql(
        "update profissionais set encaixes_dia = 0; \
         insert into bloqueios (clinica_id, id, inicio, fim, motivo, criado_por, sobre_marcados) \
           select id, gen_random_uuid(), now() - interval '1 hour', now() + interval '3 hours', 'Reunião', gen_random_uuid(), true from clinicas",
    )
    .await;
    let v = k.atende_sem_horario(json!({})).await;
    assert_eq!(k.do_dia().await, [1, 1, 0]);
    // O engano sai e volta também com o dia bloqueado.
    let id = v["id"].as_str().unwrap();
    let e = json!({ "versao": v["versao"], "pin": PIN, "motivo": "Abri a ficha errada" });
    k.certo(Cargo::Profissional, "POST", &format!("/atendimentos/{id}/engano"), e).await;
    assert_eq!(k.do_dia().await, [0, 0, 0]);
    let (st, r) = k.volta(Cargo::Profissional, k.b.passo(0).await, "desfazer").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(k.do_dia().await, [1, 1, 0]);
    // Para quem marca, os dois continuam valendo.
    let marca = json!({ "paciente_id": k.b.casas[0].paciente, "profissional_id": k.b.casas[0].profissional,
        "tipo_id": k.tipo, "inicio": v["comecou_em"], "encaixe": true });
    let (st, r) =
        k.b.pede(0, Cargo::Recepcao, "POST", &format!("{V}/agenda/compromissos"), Some(marca)).await;
    assert_eq!(st, StatusCode::CONFLICT, "{r}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn paciente_errado_tira_o_encaixe_e_a_cobranca(dono: PgPool) {
    let k = Casa::nova(dono).await;
    k.sql(
        "update tipos_atendimento set preco = 35000; \
         insert into procedimentos (clinica_id, id, nome, preco) select clinica_id, gen_random_uuid(), 'Consulta', 35000 from tipos_atendimento; \
         update tipos_atendimento t set procedimento_id = p.id from procedimentos p where p.clinica_id = t.clinica_id",
    )
    .await;
    let v = k.atende_sem_horario(json!({})).await;
    let antes = k.b.foto(0).await;
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([1, 1, 0], (1, 35_000)));
    let id = v["id"].as_str().unwrap();
    let e = json!({ "versao": v["versao"], "pin": PIN, "motivo": "Abri a ficha errada" });
    let r = k.certo(Cargo::Profissional, "POST", &format!("/atendimentos/{id}/engano"), e).await;
    assert!(r["feito"].to_string().contains("sai do dia e do que falta receber"), "{r}");
    // Nem atendido, nem cancelado, nem cobrança, nem linha na ficha de quem não esteve ali.
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([0, 0, 0], (0, 0)));
    let p = k.b.casas[0].paciente;
    let m = k.certo(Cargo::Recepcao, "GET", &format!("/pacientes/{p}/movimentos"), Value::Null).await;
    assert_eq!(m["itens"], json!([]), "{m}");
    let q = k.certo(Cargo::Recepcao, "GET", &format!("/agenda/quem/{p}"), Value::Null).await;
    assert_eq!((&q["desmarcou_ano"], &q["veio_ano"]), (&json!(0), &json!(0)), "{q}");
    let (st, r) = k.volta(Cargo::Profissional, k.b.passo(0).await, "desfazer").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    igual(&antes, &k.b.foto(0).await, "o engano desfeito devolve o horário e a cobrança");
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([1, 1, 0], (1, 35_000)));

    // Ainda aberta, a consulta não deixou nada na pessoa errada.
    let a = k.abre_pela_ficha().await;
    let raul = novo_id();
    sqlx::query("insert into pacientes (clinica_id, id, nome) values ($1, $2, 'Raul Pimenta')")
        .bind(k.b.casas[0].id)
        .bind(raul)
        .execute(&k.b.dono)
        .await
        .unwrap();
    let e = json!({ "versao": 1, "paciente_id": raul, "motivo": "Abri a ficha errada" });
    k.certo(Cargo::Profissional, "POST", &format!("/atendimentos/{a}/mover"), e).await;
    assert_eq!(k.falta_receber().await, (1, 35_000));
    k.encerra(&a, json!({})).await;
    let de: Vec<(Uuid, i64)> = sqlx::query_as(
        "select paciente_id, count(*) from compromissos where situacao = 'finalizado' group by 1",
    )
    .fetch_all(&k.b.dono)
    .await
    .unwrap();
    assert!(de.len() == 2 && de.contains(&(p, 1)) && de.contains(&(raul, 1)), "{de:?}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_servico_da_consulta_sem_horario_se_escolhe(dono: PgPool) {
    let k = Casa::nova(dono).await;
    // O retorno é dela; a sessão só outra pessoa faz; o vídeo vem antes na ordem, e não é o que se supõe de quem está na sala.
    k.sql(
        "update tipos_atendimento set preco = 35000, ordem = 2; \
         insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco, ordem, por_video) select t.clinica_id, x.id::uuid, x.nome, 20, x.preco, x.ordem, x.video \
           from tipos_atendimento t, (values ('00000000-0000-0000-0000-0000000000a1', 'Retorno', 12000, 3, false), \
             ('00000000-0000-0000-0000-0000000000a2', 'Sessão', 9000, 0, false), ('00000000-0000-0000-0000-0000000000a3', 'Por vídeo', 8000, 1, true)) x(id, nome, preco, ordem, video); \
         insert into profissional_tipos (clinica_id, profissional_id, tipo_id) select p.clinica_id, p.profissional_id, t.id \
           from profissional_tipos p join tipos_atendimento t on t.clinica_id = p.clinica_id and t.nome in ('Retorno', 'Por vídeo')",
    )
    .await;
    // Com mais de um possível, a Silvea não escolhe por ela, e a consulta continua aberta.
    let a = k.abre_pela_ficha().await;
    assert_eq!(
        k.servicos(&a).await,
        (["Por vídeo", "Consulta", "Retorno"].map(Into::into).into(), Value::Null)
    );
    let (st, v) = k.tenta_encerrar(&a, json!({})).await;
    assert_eq!((st.as_u16(), v["erro"]["codigo"].as_str()), (422, Some("falta_servico")), "{v}");
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([0, 0, 0], (0, 0)));
    k.encerra(&a, json!({ "tipo_id": k.tipo })).await;
    assert_eq!(k.falta_receber().await, (1, 35_000));
    k.atende_sem_horario(json!({ "tipo_id": "00000000-0000-0000-0000-0000000000a1" })).await;
    assert_eq!(k.falta_receber().await, (2, 47_000));
    let a = k.abre_pela_ficha().await;
    let (st, v) = k.tenta_encerrar(&a, json!({ "tipo_id": "00000000-0000-0000-0000-0000000000a2" })).await;
    assert_eq!((st.as_u16(), v["erro"]["codigo"].as_str()), (422, Some("servico_de_outro")), "{v}");
    let (st, _) = k.tenta_encerrar(&a, json!({ "tipo_id": novo_id() })).await;
    assert_eq!(st.as_u16(), 422);
    // Ninguém disse o que ela faz: valem os da clínica, e ainda é ela quem diz. Sem serviço nenhum, encerra do mesmo jeito.
    k.sql("delete from profissional_tipos").await;
    assert_eq!(k.servicos(&a).await.0, ["Sessão", "Por vídeo", "Consulta", "Retorno"]);
    let (st, v) = k.tenta_encerrar(&a, json!({})).await;
    assert_eq!((st.as_u16(), v["erro"]["codigo"].as_str()), (422, Some("falta_servico")), "{v}");
    k.encerra(&a, json!({ "tipo_id": "00000000-0000-0000-0000-0000000000a2" })).await;
    assert_eq!(k.falta_receber().await, (3, 56_000));
    k.sql("update tipos_atendimento set ativo = false").await;
    let v = k.atende_sem_horario(json!({})).await;
    assert_eq!((&v["situacao"], &v["compromisso_id"]), (&json!("encerrado"), &Value::Null));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn os_servicos_da_consulta_sao_so_de_quem_atende(dono: PgPool) {
    let k = Casa::nova(dono).await;
    let a = k.abre_pela_ficha().await;
    // Quem atende sem ver a agenda também encerra.
    k.sql("update usuarios set permissoes_menos = 1").await;
    assert_eq!(k.servicos(&a).await, (vec!["Consulta".to_owned()], Value::Null));
    let rota = format!("{V}/atendimentos/{a}/servicos");
    assert_eq!(k.b.pede(1, Cargo::Profissional, "GET", &rota, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(k.b.pede(0, Cargo::Recepcao, "GET", &rota, None).await.0, StatusCode::FORBIDDEN);
    // Com horário não há o que perguntar.
    k.encerra(&a, json!({})).await;
    assert_eq!(k.servicos(&a).await, (vec![], Value::Null));
}

/// A recepção marcou Consulta com a pessoa já na sala, e quem atendeu fez um retorno.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn marcado_no_meio_da_consulta_vale_o_que_quem_atendeu_fez(dono: PgPool) {
    let k = Casa::nova(dono).await;
    k.sql(
        "update tipos_atendimento set preco = 35000; \
         insert into tipos_atendimento (clinica_id, id, nome, duracao_min, preco) select clinica_id, '00000000-0000-0000-0000-0000000000a1', 'Retorno', 20, 12000 from tipos_atendimento; \
         insert into profissional_tipos (clinica_id, profissional_id, tipo_id) select clinica_id, profissional_id, '00000000-0000-0000-0000-0000000000a1' from profissional_tipos",
    )
    .await;
    let retorno = json!({ "tipo_id": "00000000-0000-0000-0000-0000000000a1" });
    let a = k.abre_pela_ficha().await;
    let c = k.hoje().await;
    let (_, m) = k.servicos(&a).await;
    assert_eq!((&m["nome"], &m["fechado"]), (&json!("Consulta"), &json!(false)));
    let (st, _) = k.tenta_encerrar(&a, json!({ "tipo_id": novo_id() })).await;
    assert_eq!(st.as_u16(), 422);
    let (st, v) = k.tenta_encerrar(&a, retorno.clone()).await;
    assert_eq!((st, &v["valeu_o_marcado"]), (StatusCode::OK, &Value::Null), "{v}");
    assert_eq!((k.do_dia().await, k.falta_receber().await), ([1, 1, 0], (1, 12_000)));

    // Sem dizer nada, vale o que a recepção escolheu.
    let a = k.abre_pela_ficha().await;
    k.hoje().await;
    k.encerra(&a, json!({})).await;
    assert_eq!(k.falta_receber().await, (2, 47_000));

    // Já pago no balcão: vale o que foi cobrado, e a resposta diz qual.
    let a = k.abre_pela_ficha().await;
    let c2 = k.hoje().await;
    assert_ne!(c, c2);
    let pago = json!({ "forma": "pix", "valor": 35_000, "versao": 1, "vistos": 0 });
    k.certo(Cargo::Recepcao, "POST", &format!("/balcao/{c2}"), pago).await;
    assert_eq!(k.servicos(&a).await.1["fechado"], json!(true));
    let (st, v) = k.tenta_encerrar(&a, retorno).await;
    assert_eq!((st, &v["valeu_o_marcado"]), (StatusCode::OK, &json!("Consulta")), "{v}");
    let de: Uuid = sqlx::query_scalar("select tipo_id from compromissos where id = $1::uuid")
        .bind(&c2)
        .fetch_one(&k.b.dono)
        .await
        .unwrap();
    assert_eq!((de, k.falta_receber().await), (k.tipo, (2, 47_000)));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_que_ja_foi_pago_no_paciente_errado_fica_no_caixa_e_avisa(dono: PgPool) {
    let k = Casa::nova(dono).await;
    k.sql("update tipos_atendimento set preco = 35000").await;
    let v = k.atende_sem_horario(json!({})).await;
    let c = v["compromisso_id"].as_str().unwrap();
    let pago = json!({ "forma": "pix", "valor": 35_000, "versao": 2, "vistos": 0 });
    k.certo(Cargo::Recepcao, "POST", &format!("/balcao/{c}"), pago).await;
    assert_eq!(k.falta_receber().await, (0, 0));
    let id = v["id"].as_str().unwrap();
    let e = json!({ "versao": v["versao"], "pin": PIN, "motivo": "Abri a ficha errada" });
    let r = k.certo(Cargo::Profissional, "POST", &format!("/atendimentos/{id}/engano"), e).await;
    assert!(r["feito"].to_string().contains("já recebido por esta visita continua no caixa"), "{r}");
    // Quem atende não vê o valor, e o dinheiro não sai sozinho.
    assert!(!r["feito"].to_string().contains("350"), "{r}");
    let entrou: i64 =
        sqlx::query_scalar("select sum(valor)::bigint from lancamentos where situacao = 'confirmado'")
            .fetch_one(&k.b.dono)
            .await
            .unwrap();
    assert_eq!((entrou, k.falta_receber().await), (35_000, (0, 0)));
}

impl Casa {
    /// O que um pedido custou ao desfazer: perguntas ao banco e passos gravados, e se veio o cabeçalho do botão.
    async fn custo(&self, metodo: &str, rota: &str, corpo: Value) -> (Value, (i64, i64, bool)) {
        let conta = async || -> (i64, i64) {
            sqlx::query_as(
                "select (select case when is_called then last_value else 0 end from perguntas), (select count(*) from passos)",
            )
            .fetch_one(&self.b.dono)
            .await
            .unwrap()
        };
        let antes = conta().await;
        let casa = &self.b.casas[0];
        let cookie = format!("{COOKIE}={}", casa.pessoas[&Cargo::Profissional].token);
        let corpo = (!corpo.is_null()).then_some(corpo);
        let (st, h, v) =
            self.b.pede_cru(casa.slug, Some(&cookie), metodo, &format!("{V}{rota}"), corpo).await;
        assert!(st.is_success(), "{metodo} {rota}: {st} {v}");
        let depois = conta().await;
        (v, (depois.0 - antes.0, depois.1 - antes.1, h.contains_key("x-passo")))
    }
}

/// O rascunho que se salva sozinho nunca vira passo, e por isso não pergunta por ele. Começar e apagar, ao lado,
/// seguem com o botão na hora e com a volta inteira.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn rascunho_nao_pergunta_e_o_vizinho_segue_com_volta(dono: PgPool) {
    const NADA: (i64, i64, bool) = (0, 0, false);
    const PASSO: (i64, i64, bool) = (1, 1, true);
    let k = Casa::nova(dono).await;
    // A mesma função, contando cada vez que alguém chama.
    sqlx::raw_sql(
        "create sequence perguntas; \
         create or replace function passo_feito(p_clinica uuid, p_passos uuid[]) \
         returns table (id uuid, alvo text, acao text, desfaz uuid, refaz uuid) \
         language sql volatile security definer set search_path = public, pg_temp as $$ \
           select nextval('perguntas'); \
           select p.id, p.alvo, p.acao, p.desfaz, p.refaz from passos p \
           where p.clinica_id = p_clinica and p.id = any(p_passos) order by p.id desc limit 1 $$; \
         insert into modulos_clinica (clinica_id, modulo, estado) \
           select c.id, m, 'ligado' from clinicas c, unnest(array['calculos', 'nutricao']) m; \
         insert into alimentos (id, nome, busca, grupo, fonte, por_100g) values \
           ('00000000-0000-0000-0000-00000000000a', 'Arroz, exemplo', 'arroz, exemplo', 'Cereais', 'Fonte de mentira', '{\"kcal\":130}')",
    )
    .execute(&k.b.dono)
    .await
    .unwrap();
    let paciente = k.b.casas[0].paciente;
    let id = |v: &Value| v["id"].as_str().unwrap().to_owned();

    k.b.atende(&["medica"]).await;
    let (r, c) = k.custo("POST", "/receitas", json!({ "paciente_id": paciente, "itens": [] })).await;
    assert_eq!(c, PASSO);
    let receita = format!("/receitas/{}", id(&r));
    let itens = json!([{ "nome": "Chá de camomila" }]);
    let (r, c) = k.custo("PUT", &receita, json!({ "versao": r["versao"], "itens": itens })).await;
    assert_eq!((c, &r["itens"][0]["nome"]), (NADA, &json!("Chá de camomila")));

    let novo = json!({ "id": novo_id(), "paciente_id": paciente, "modelo_id": "01930000-0000-7000-8000-5113ea000003",
        "campos": { "procedimento": "Infiltração" } });
    let (d, c) = k.custo("POST", "/documentos", novo).await;
    assert_eq!(c, PASSO);
    let documento = format!("/documentos/{}", id(&d));
    let (d, c) =
        k.custo("PUT", &documento, json!({ "versao": d["versao"], "titulo": "Termo do joelho" })).await;
    assert_eq!((c, &d["titulo"]), (NADA, &json!("Termo do joelho")));

    let contas = format!("/pacientes/{paciente}/calculos");
    assert_eq!(k.custo("POST", &contas, json!({ "valores": { "peso": 60 } })).await.1, NADA);

    // O diário não mudou: apagar volta com o que o rascunho tinha guardado por último.
    for (rota, campo, certo) in [(&receita, "itens", &r["itens"]), (&documento, "titulo", &d["titulo"])] {
        assert_eq!(k.custo("DELETE", rota, Value::Null).await.1, PASSO, "{rota}");
        let (st, v) = k.volta(Cargo::Profissional, k.b.passo(0).await, "desfazer").await;
        assert_eq!(st, StatusCode::OK, "{rota}: {v}");
        assert_eq!(&k.certo(Cargo::Profissional, "GET", rota, Value::Null).await[campo], certo, "{rota}");
    }

    sqlx::query("update profissionais set conselho = 'CRN 12345 SP'").execute(&k.b.dono).await.unwrap();
    k.b.app.esquece(k.b.casas[0].id).await;
    k.b.atende(&["nutricao"]).await;
    let planos = format!("/pacientes/{paciente}/planos-alimentares");
    let (p, c) = k.custo("POST", &planos, json!({ "nome": "Plano da Nair" })).await;
    assert_eq!(c, PASSO);
    let plano = format!("/planos-alimentares/{}", id(&p));
    let arroz = json!({ "alimento_id": "00000000-0000-0000-0000-00000000000a", "gramas": 200, "medida": "colher de sopa", "quantidade": 8 });
    let (p, c) = k
        .custo(
            "PUT",
            &plano,
            json!({ "versao": p["versao"], "nome": "Plano da Nair",
                "refeicoes": [{ "nome": "Almoço", "hora": "12:30", "nota": null, "itens": [arroz] }] }),
        )
        .await;
    assert_eq!((c, &p["refeicoes"][0]["nome"]), (NADA, &json!("Almoço")));
    assert_eq!(k.custo("DELETE", &plano, Value::Null).await.1, PASSO);
}

/// A alergia que veio da planilha numa coluna que ninguém reconheceu, guardada fechada por quem não lê prontuário, segura a
/// receita do mesmo jeito: o que se lê é o texto com o nome da coluna junto.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn alergia_de_coluna_estranha_segura_a_receita(dono: PgPool) {
    let c = Casa::nova(dono).await;
    let csv = "Nome;Nascimento;Empolou com\nHilda Prado;01/02/1950;dipirona\n";
    let rota = format!("{V}/importacoes/enviar?tipo=pacientes&nome=lista.csv");
    let (st, _, v) = c.b.pede_arquivo(0, Cargo::Gerencia, "POST", &rota, csv.as_bytes().to_vec()).await;
    let mut v: Value = serde_json::from_slice(&v).unwrap();
    assert!(st.is_success() && v["colunas"][2]["pergunta"] == true, "{v}");
    assert!(!v.to_string().contains("dipirona"), "a gerência sem prontuário não lê: {v}");
    let um = format!("/importacoes/{}", v["id"].as_str().unwrap());
    for (passo, corpo, chega) in
        [("conferir", json!({}), "conferida"), ("confirmar", json!({ "guardar": true }), "pronta")]
    {
        let mut corpo = corpo;
        corpo["versao"] = v["versao"].clone();
        c.certo(Cargo::Gerencia, "POST", &format!("{um}/{passo}"), corpo).await;
        while v["situacao"] != chega {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            v = c.certo(Cargo::Gerencia, "GET", &um, Value::Null).await;
        }
    }
    let p: Uuid = sqlx::query_scalar("select id from pacientes where nome = 'Hilda Prado'")
        .fetch_one(&c.b.dono)
        .await
        .unwrap();
    let med = novo_id();
    sqlx::query("insert into medicamentos (id, nome, busca, unidade, tipo, substancias) values ($1, 'Paracetamol 500 mg', 'paracetamol 500 mg', 'comprimido', 'simples', '{paracetamol}')")
        .bind(med)
        .execute(&c.b.dono)
        .await
        .unwrap();
    let e = json!({ "paciente_id": p, "itens": [{ "medicamento_id": med, "dose": 1, "vezes": 3, "dias": 5, "quantidade": 15 }] });
    let r = c.certo(Cargo::Profissional, "POST", "/receitas", e).await;
    let rota = format!("{V}/receitas/{}/assinar", r["id"].as_str().unwrap());
    let corpo = json!({ "versao": r["versao"], "pin": PIN });
    let (st, v) = c.b.pede(0, Cargo::Profissional, "POST", &rota, Some(corpo)).await;
    assert_eq!(st, StatusCode::CONFLICT, "{v}");
    assert!(v.to_string().to_lowercase().contains("dipirona"), "{v}");
}
