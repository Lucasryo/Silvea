//! O sistema inteiro ligado: um passo que passa por agenda, caixa e prontuário volta de uma vez, e o paciente marca
//! o próprio horário.
#![allow(clippy::unwrap_used, clippy::panic)]

use apoio::{Banca, PIN, igual};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Request, StatusCode, header},
};
use nucleo::{Cargo, novo_id};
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
    let (st, v, _) =
        k.celular(&segredo, &mut cookie, "/p/vagas", json!({ "tipo_id": k.tipo, "de": amanha })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let vagas = v["itens"].as_array().unwrap().clone();
    assert!(vagas.len() > 10);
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
    let pago = json!({ "id": novo_id(), "valor": 30000, "descricao": "Consulta", "forma": "pix" });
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
