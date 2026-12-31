//! O paciente entra na conversa por vídeo com o link do horário dele. Junta a porta dos documentos com a sala do vídeo,
//! que não se conhecem: por isso mora aqui, como `online`.

use axum::{
    Json, Router, extract::State, http::StatusCode, middleware::map_response, response::Response,
    routing::post,
};
use documentos::{links::Assunto, nao_guarda, porta::Batida};
use nucleo::{
    App, Resposta,
    banco::Tx,
    desfazer::{
        Area,
        Rota::{self, Sem},
    },
    erro::Corpo,
};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;
use video::{Entrada, Ouve, Recados, Visita};

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/p/video", Sem("Só mostra quando a sala abre e o que se lê antes.")),
    ("POST", "/p/video/entrar", Sem("O sim fica no prontuário com a hora. A pessoa sai quando quiser.")),
    ("POST", "/p/video/sinais", Sem("É o acerto entre os dois aparelhos, que se apaga sozinho.")),
    ("POST", "/p/video/ouvir", Sem("Só espera o recado do outro aparelho.")),
    ("POST", "/p/video/foto", Sem("O sim fica anotado. Quem recebeu a foto tira da ficha o arquivo.")),
    ("POST", "/p/video/sair", Sem("Entre de novo enquanto a sala estiver aberta.")),
];

pub fn area() -> Area {
    Area::nova("distancia", &[], &[], ROTAS)
}

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/p/video", post(situacao))
        .route("/p/video/entrar", post(entra))
        .route("/p/video/sinais", post(manda))
        .route("/p/video/ouvir", post(ouve))
        .route("/p/video/foto", post(foto))
        .route("/p/video/sair", post(sai))
        .layer(map_response(nao_guarda))
}

/// Os dois links que são de um horário. Os outros não sabem que existe vídeo.
async fn abre(app: &App, b: &Batida) -> Resposta<(Tx, Uuid)> {
    let (tx, l) = b.para(app, &[Assunto::Chegada, Assunto::Preconsulta]).await?;
    Ok((tx, l.assunto_id))
}

fn visita(b: &Batida, compromisso: Uuid) -> Visita<'_> {
    Visita { clinica: &b.clinica, compromisso, link: b.link_resumo() }
}

async fn situacao(State(app): State<App>, b: Batida) -> Resposta<Json<Value>> {
    let (tx, c) = abre(&app, &b).await?;
    Ok(Json(video::situacao(&app, tx, &visita(&b, c)).await?))
}

async fn entra(State(app): State<App>, b: Batida, Corpo(e): Corpo<Entrada>) -> Resposta<Json<Value>> {
    let (tx, c) = abre(&app, &b).await?;
    Ok(Json(video::entra(&app, tx, &visita(&b, c), e).await?))
}

async fn manda(State(app): State<App>, b: Batida, Corpo(r): Corpo<Recados>) -> Resposta<StatusCode> {
    let (tx, c) = abre(&app, &b).await?;
    video::manda(&app, tx, &visita(&b, c), r).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn ouve(State(app): State<App>, b: Batida, Corpo(o): Corpo<Ouve>) -> Resposta<Response> {
    let (tx, c) = abre(&app, &b).await?;
    video::ouve(app, tx, &visita(&b, c), o).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Foto {
    passe: String,
    id: Uuid,
}

async fn foto(State(app): State<App>, b: Batida, Corpo(f): Corpo<Foto>) -> Resposta<Json<Value>> {
    let (tx, c) = abre(&app, &b).await?;
    Ok(Json(video::autoriza_foto(tx, &visita(&b, c), &f.passe, f.id).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SoPasse {
    passe: String,
}

async fn sai(State(app): State<App>, b: Batida, Corpo(p): Corpo<SoPasse>) -> Resposta<StatusCode> {
    let (tx, c) = abre(&app, &b).await?;
    video::sai(tx, &visita(&b, c), &p.passe).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use std::time::Instant;

    use apoio::{Banca, PIN};
    use axum::{
        body::{Body, to_bytes},
        http::{Request, header},
    };
    use ia::Ia;
    use nucleo::{
        Cargo::{self, Enfermagem, Financeiro, Gerencia, Profissional, Recepcao},
        eventos, novo_id,
    };
    use serde_json::json;
    use sqlx::PgPool;
    use tower::ServiceExt as _;

    use super::*;

    const LUGAR: &str = "Campinas, Cambuí";

    /// O navegador do paciente: o segredo do link e o cookie de quem já se conferiu.
    #[derive(Clone)]
    struct Celular {
        slug: &'static str,
        segredo: String,
        cookie: Option<String>,
    }

    async fn banca(dono: PgPool) -> Banca {
        let b =
            Banca::nova_com(dono, |app| crate::rotas::todas(app, "/nao-existe", Ia::nova(None, None))).await;
        sqlx::raw_sql(
            "update pacientes set nascimento = '1968-03-14'; \
             insert into modulos_clinica (clinica_id, modulo, estado) select id, 'telemedicina', 'ligado' from clinicas \
                 on conflict (clinica_id, modulo) do update set estado = 'ligado'",
        )
        .execute(&b.dono)
        .await
        .unwrap();
        for c in &b.casas {
            b.app.esquece_modulos(c.id).await;
        }
        b
    }

    async fn horario(b: &Banca, casa: usize, por_video: bool, daqui: &str) -> Uuid {
        let c = &b.casas[casa];
        let (tipo, id) = (novo_id(), novo_id());
        sqlx::query(
            "insert into tipos_atendimento (clinica_id, id, nome, duracao_min, por_video) values ($1, $2, 'Sessão', 45, $3)",
        )
        .bind(c.id)
        .bind(tipo)
        .bind(por_video)
        .execute(&b.dono)
        .await
        .unwrap();
        sqlx::query(
            "insert into compromissos (clinica_id, id, paciente_id, profissional_id, tipo_id, inicio, fim, encaixe, criado_por) \
             values ($1, $2, $3, $4, $5, now() + $6::text::interval, now() + $6::text::interval + interval '45 minutes', true, $2)",
        )
        .bind(c.id)
        .bind(id)
        .bind(c.paciente)
        .bind(c.profissional)
        .bind(tipo)
        .bind(daqui)
        .execute(&b.dono)
        .await
        .unwrap();
        id
    }

    async fn celular(b: &Banca, c: &mut Celular, rota: &str, corpo: Value) -> (u16, Value) {
        let mut p = Request::post(format!("/api/v1{rota}"))
            .header(header::HOST, format!("{}.localhost:8081", c.slug))
            .header("x-link", &c.segredo)
            .header("x-silvea", "1")
            .header("x-real-ip", "10.0.0.1")
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(k) = &c.cookie {
            p = p.header(header::COOKIE, k);
        }
        let r = b.rotas.clone().oneshot(p.body(Body::from(corpo.to_string())).unwrap()).await.unwrap();
        let (st, h) = (r.status().as_u16(), r.headers().clone());
        if let Some(k) = h.get(header::SET_COOKIE) {
            c.cookie = Some(k.to_str().unwrap().split(';').next().unwrap().to_owned());
        }
        assert!(h[header::CACHE_CONTROL].to_str().unwrap().contains("no-store"), "{rota}");
        let v =
            serde_json::from_slice(&to_bytes(r.into_body(), 1 << 20).await.unwrap()).unwrap_or(Value::Null);
        (st, v)
    }

    /// O link da chegada, já aberto com a data de nascimento.
    async fn link(b: &Banca, casa: usize, compromisso: Uuid) -> Celular {
        let e = json!({ "assunto": "chegada", "assunto_id": compromisso });
        let (st, l) = b.pede(casa, Recepcao, "POST", "/api/v1/links", Some(e)).await;
        assert_eq!(st, StatusCode::CREATED, "{l}");
        let segredo = l["url"].as_str().unwrap().split_once('#').unwrap().1.to_owned();
        let mut c = Celular { slug: b.casas[casa].slug, segredo, cookie: None };
        let (st, v) = celular(b, &mut c, "/p/abrir", json!({ "nascimento": "1968-03-14" })).await;
        assert_eq!(st, 200, "{v}");
        c
    }

    async fn equipe(b: &Banca, casa: usize, cargo: Cargo, rota: &str, corpo: Value) -> (u16, Value) {
        let (st, v) = b.pede(casa, cargo, "POST", &format!("/api/v1{rota}"), Some(corpo)).await;
        (st.as_u16(), v)
    }

    fn erro(r: &(u16, Value)) -> (u16, &str) {
        (r.0, r.1["erro"]["codigo"].as_str().unwrap_or(""))
    }

    fn texto(v: &Value) -> String {
        v.as_str().unwrap().to_owned()
    }

    async fn atende(b: &Banca, casa: usize, compromisso: Uuid) -> String {
        let r =
            equipe(b, casa, Profissional, "/atendimentos", json!({ "compromisso_id": compromisso })).await;
        assert_eq!(r.0, 201, "{}", r.1);
        texto(&r.1["id"])
    }

    /// Lê, aceita e entra, como a tela faz.
    async fn aceita(b: &Banca, c: &mut Celular) -> (u16, Value) {
        let (st, v) = celular(b, c, "/p/video", json!({})).await;
        assert_eq!((st, &v["ligado"]), (200, &json!(true)), "{v}");
        let e = json!({ "termo": v["termo"]["resumo"], "aceito": true, "lugar": LUGAR });
        celular(b, c, "/p/video/entrar", e).await
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn a_conversa_inteira_do_link_ao_papel(dono: PgPool) {
        let b = banca(dono).await;
        let ouvinte = tokio::spawn(eventos::ouve(b.app.clone()));
        let h = horario(&b, 0, true, "10 minutes").await;
        let mut cel = link(&b, 0, h).await;

        let (st, v) = celular(&b, &mut cel, "/p/video", json!({})).await;
        assert_eq!(
            (st, &v["janela"], &v["sala"], &v["rele"]),
            (200, &json!("aberta"), &json!(null), &json!(false))
        );
        let resumo = texto(&v["termo"]["resumo"]);
        let entra = |termo: &str, aceito: bool, lugar: &str| json!({ "termo": termo, "aceito": aceito, "lugar": lugar });
        for (e, certo) in [
            (entra(&resumo, true, " "), (422, "falta_lugar")),
            (entra(&resumo, false, LUGAR), (422, "falta_aceite")),
            (entra(&resumo, true, LUGAR), (409, "chegue_antes")),
        ] {
            assert_eq!(erro(&celular(&b, &mut cel, "/p/video/entrar", e).await), certo);
        }
        assert_eq!(celular(&b, &mut cel, "/p/chegada", json!({})).await.0, 200);
        let r = celular(&b, &mut cel, "/p/video/entrar", entra(&"0".repeat(64), true, LUGAR)).await;
        assert_eq!(erro(&r), (409, "termo_mudou"));
        let (st, p) = aceita(&b, &mut cel).await;
        assert_eq!((st, &p["caminhos"], &p["sala"]["lugar"]), (200, &json!([]), &json!(LUGAR)), "{p}");
        let (sala, passe) = (texto(&p["sala"]["id"]), texto(&p["passe"]));

        // Quem atende vê na agenda que a pessoa já está lá, e abre a mesma sala.
        let (_, l) = b.pede(0, Recepcao, "GET", "/api/v1/videos", None).await;
        assert_eq!(
            (&l["itens"][0]["compromisso_id"], &l["itens"][0]["na_sala"]),
            (&json!(h), &json!(true)),
            "{l}"
        );
        let a = atende(&b, 0, h).await;
        let (st, e) = equipe(&b, 0, Profissional, &format!("/atendimentos/{a}/video"), json!({})).await;
        assert_eq!((st, &e["sala"]["id"]), (200, &json!(sala)), "{e}");
        let dela = texto(&e["passe"]);
        assert_ne!(dela, passe);

        // O recado de um acorda o outro, na ordem, e só o do outro lado chega.
        let ouvir = json!({ "passe": passe, "depois": 0, "versao": e["sala"]["versao"] });
        let t = Instant::now();
        let (o, m) = tokio::join!(celular(&b, &mut cel, "/p/video/ouvir", ouvir), async {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            let s = json!({ "passe": dela, "sinais": [{ "oferta": 1 }, { "gelo": 2 }] });
            equipe(&b, 0, Profissional, &format!("/videos/{sala}/sinais"), s).await
        });
        assert_eq!(
            (m.0, o.0, &o.1["sinais"]),
            (204, 200, &json!([{ "oferta": 1 }, { "gelo": 2 }])),
            "{}",
            o.1
        );
        assert!(t.elapsed().as_secs() < 10, "a espera precisa acordar, e não vencer");
        let s = json!({ "passe": passe, "sinais": [{ "resposta": 3 }] });
        assert_eq!(celular(&b, &mut cel, "/p/video/sinais", s).await.0, 204);
        let o = json!({ "passe": dela, "depois": 0, "versao": 0 });
        let r = equipe(&b, 0, Profissional, &format!("/videos/{sala}/ouvir"), o).await;
        assert_eq!((r.0, &r.1["sinais"]), (200, &json!([{ "resposta": 3 }])));

        // Antes de começar não há foto; depois, uma por vez, e repetir não soma.
        let foto = json!({ "passe": passe, "id": novo_id() });
        assert_eq!(erro(&celular(&b, &mut cel, "/p/video/foto", foto.clone()).await), (409, "nao_comecou"));
        let r =
            equipe(&b, 0, Profissional, &format!("/videos/{sala}/comecou"), json!({ "passe": dela })).await;
        assert!(r.0 == 200 && r.1["comecou_em"].is_string(), "{}", r.1);
        for _ in 0..2 {
            let r = celular(&b, &mut cel, "/p/video/foto", foto.clone()).await;
            assert_eq!((r.0, &r.1["fotos"]), (200, &json!(1)), "{}", r.1);
        }

        // Encerrar o vídeo deixa o atendimento aberto, e o paciente não volta sozinho.
        let r = equipe(&b, 0, Profissional, &format!("/videos/{sala}/encerrar"), json!({})).await;
        assert_eq!((r.0, &r.1["encerrado_como"]), (200, &json!("equipe")), "{}", r.1);
        assert_eq!(erro(&aceita(&b, &mut cel).await), (409, "encerrado"));
        let s = json!({ "passe": dela, "sinais": [{ "x": 1 }] });
        let r = equipe(&b, 0, Profissional, &format!("/videos/{sala}/sinais"), s).await;
        assert_eq!(erro(&r), (409, "encerrado"));
        let sobrou: i64 =
            sqlx::query_scalar("select count(*) from video_sinais").fetch_one(&b.dono).await.unwrap();
        assert_eq!(sobrou, 0, "o recado tem endereço de rede e se apaga");
        let (_, v) = b.pede(0, Profissional, "GET", &format!("/api/v1/atendimentos/{a}"), None).await;
        assert_eq!(v["situacao"], "aberto");
        let (_, v) = b.pede(0, Profissional, "GET", &format!("/api/v1/atendimentos/{a}/video"), None).await;
        assert_eq!(v["conversas"][0]["lugar"], LUGAR);
        assert_eq!(v["conversas"][0]["termo_resumo"], resumo);
        let (_, papel) = b.papel(0, Profissional, &format!("/api/v1/atendimentos/{a}/papel")).await;
        assert!(papel.contains("Atendimento por vídeo, das") && papel.contains(LUGAR), "{papel}");

        // Reaberta por quem atende: o sim de há pouco continua valendo, sem ler de novo.
        let (st, e) = equipe(&b, 0, Profissional, &format!("/atendimentos/{a}/video"), json!({})).await;
        assert_eq!((st, e["sala"]["aceito_em"].is_string()), (201, true), "{e}");
        assert_eq!(aceita(&b, &mut cel).await.0, 200);

        // Encerrar o atendimento fecha a sala junto.
        let r = b.pede(0, Profissional, "PUT", &format!("/api/v1/atendimentos/{a}/rascunho"),
            Some(json!({ "versao": v["versao"].as_i64().unwrap_or(1), "texto": "Conversamos por vídeo. Volta em um mês." }))).await;
        assert_eq!(r.0, StatusCode::OK, "{}", r.1);
        let e = json!({ "versao": r.1["versao"], "pin": PIN });
        let r = equipe(&b, 0, Profissional, &format!("/atendimentos/{a}/encerrar"), e).await;
        assert_eq!(r.0, 200, "{}", r.1);
        let (st, v) = celular(&b, &mut cel, "/p/video", json!({})).await;
        assert_eq!(
            (st, &v["janela"], &v["sala"]["encerrado_como"]),
            (200, &json!("fechada"), &json!("atendimento"))
        );
        assert_eq!(aceita(&b, &mut cel).await.0, 409);
        let r = equipe(&b, 0, Profissional, &format!("/atendimentos/{a}/video"), json!({})).await;
        assert_eq!(erro(&r), (409, "encerrado"));
        ouvinte.abort();
    }

    /// Conferir quem pergunta grava a presença. Com novidade à espera, é uma conferência só até a resposta.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn cada_pergunta_confere_uma_vez(dono: PgPool) {
        let b = banca(dono).await;
        let h = horario(&b, 0, true, "0 minutes").await;
        let mut cel = link(&b, 0, h).await;
        celular(&b, &mut cel, "/p/chegada", json!({})).await;
        let passe = texto(&aceita(&b, &mut cel).await.1["passe"]);
        let a = atende(&b, 0, h).await;
        let (_, e) = equipe(&b, 0, Profissional, &format!("/atendimentos/{a}/video"), json!({})).await;
        let (sala, dela) = (texto(&e["sala"]["id"]), texto(&e["passe"]));
        let s = json!({ "passe": passe, "sinais": [{ "oferta": 1 }] });
        assert_eq!(celular(&b, &mut cel, "/p/video/sinais", s).await.0, 204);
        sqlx::raw_sql(
            "create sequence conferidas; \
             create function conta_conferida() returns trigger language plpgsql security definer as $$ \
               begin perform nextval('conferidas'); return null; end $$; \
             create trigger z_conta after update of visto_equipe on videos for each row execute function conta_conferida()",
        )
        .execute(&b.dono)
        .await
        .unwrap();
        let o = json!({ "passe": dela, "depois": 0, "versao": e["sala"]["versao"] });
        let r = equipe(&b, 0, Profissional, &format!("/videos/{sala}/ouvir"), o).await;
        assert_eq!((r.0, &r.1["sinais"]), (200, &json!([{ "oferta": 1 }])), "{}", r.1);
        let vezes: (i64, bool) =
            sqlx::query_as("select last_value, is_called from conferidas").fetch_one(&b.dono).await.unwrap();
        assert_eq!(vezes, (1, true));
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn so_entra_quem_atende_e_so_o_ultimo_aparelho_de_cada_lado(dono: PgPool) {
        let b = banca(dono).await;
        let h = horario(&b, 0, true, "0 minutes").await;
        let mut cel = link(&b, 0, h).await;
        celular(&b, &mut cel, "/p/chegada", json!({})).await;
        let a = atende(&b, 0, h).await;
        let rota = format!("/atendimentos/{a}/video");
        for c in [Recepcao, Enfermagem, Financeiro, Gerencia] {
            assert_eq!(equipe(&b, 0, c, &rota, json!({})).await.0, 403, "{c:?}");
        }
        let (_, e) = equipe(&b, 0, Profissional, &rota, json!({})).await;
        let (sala, dela) = (texto(&e["sala"]["id"]), texto(&e["passe"]));
        let (_, p) = aceita(&b, &mut cel).await;
        let passe = texto(&p["passe"]);

        // O vizinho, com tudo o que tem direito na casa dele, não acha nada.
        assert_eq!(
            b.pede(1, Profissional, "GET", &format!("/api/v1{rota}"), None).await.0,
            StatusCode::NOT_FOUND
        );
        for (r, c) in [
            (rota.clone(), json!({})),
            (format!("/videos/{sala}/sinais"), json!({ "passe": dela, "sinais": [{ "x": 1 }] })),
            (format!("/videos/{sala}/ouvir"), json!({ "passe": dela, "depois": 0, "versao": 0 })),
            (format!("/videos/{sala}/comecou"), json!({ "passe": dela })),
            (format!("/videos/{sala}/encerrar"), json!({})),
        ] {
            assert_eq!(equipe(&b, 1, Profissional, &r, c).await.0, 404, "{r}");
        }
        let (_, l) = b.pede(1, Gerencia, "GET", "/api/v1/videos", None).await;
        assert_eq!(l["itens"], json!([]));
        // O link desta clínica, no endereço da outra.
        let mut fora = Celular { slug: "aroeira", ..cel.clone() };
        for r in ["/p/video", "/p/video/sair"] {
            assert!(celular(&b, &mut fora, r, json!({ "passe": passe })).await.0 >= 400, "{r}");
        }
        // Sem ter dito a data de nascimento neste aparelho, o link sozinho não abre.
        let mut outro = Celular { cookie: None, ..cel.clone() };
        assert!(celular(&b, &mut outro, "/p/video", json!({})).await.0 >= 400);

        // Entrou de outro aparelho: o primeiro sai. Um passe não serve do outro lado.
        let (_, novo) = aceita(&b, &mut cel).await;
        let ouvir = |p: &str| json!({ "passe": p, "depois": 0, "versao": 0 });
        let r = celular(&b, &mut cel, "/p/video/ouvir", ouvir(&passe)).await;
        assert_eq!(erro(&r), (409, "outro_aparelho"));
        assert_eq!(celular(&b, &mut cel, "/p/video/ouvir", ouvir(&texto(&novo["passe"]))).await.0, 200);
        assert_eq!(
            erro(&celular(&b, &mut cel, "/p/video/ouvir", ouvir(&dela)).await),
            (409, "outro_aparelho")
        );
        let ouve = format!("/videos/{sala}/ouvir");
        for p in [texto(&novo["passe"]), "curto".into(), "0".repeat(64)] {
            assert_eq!(erro(&equipe(&b, 0, Profissional, &ouve, ouvir(&p)).await), (409, "outro_aparelho"));
        }
        // Recado grande demais, vazio ou que não é recado.
        let passe = texto(&novo["passe"]);
        for s in [json!([]), json!([1]), json!([{ "x": "y".repeat(70_000) }])] {
            let r = celular(&b, &mut cel, "/p/video/sinais", json!({ "passe": passe, "sinais": s })).await;
            assert_eq!(erro(&r), (422, "pedido_invalido"));
        }
        // Saiu: a sala fica, e quem atende vê que ele não está mais lá.
        assert_eq!(celular(&b, &mut cel, "/p/video/sair", json!({ "passe": passe })).await.0, 204);
        let (_, v) = b.pede(0, Profissional, "GET", &format!("/api/v1{rota}"), None).await;
        assert_eq!((&v["sala"]["paciente_aqui"], &v["sala"]["encerrado_em"]), (&json!(false), &json!(null)));
        let r =
            equipe(&b, 0, Profissional, &format!("/videos/{sala}/comecou"), json!({ "passe": dela })).await;
        assert_eq!(erro(&r), (409, "sem_paciente"));
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn fora_da_hora_fora_do_jeito_e_fora_da_profissao(dono: PgPool) {
        let b = banca(dono).await;
        // Não é por vídeo: a tela do paciente continua a de sempre.
        let h = horario(&b, 0, false, "0 minutes").await;
        let mut cel = link(&b, 0, h).await;
        assert_eq!(celular(&b, &mut cel, "/p/video", json!({})).await.1, json!({ "ligado": false }));
        let e = json!({ "termo": "x", "aceito": true, "lugar": LUGAR });
        celular(&b, &mut cel, "/p/chegada", json!({})).await;
        assert_eq!(celular(&b, &mut cel, "/p/video/entrar", e.clone()).await.0, 403);

        // Passou para vídeo na agenda, e volta como foi.
        let versao: i32 = sqlx::query_scalar("select versao from compromissos where id = $1")
            .bind(h)
            .fetch_one(&b.dono)
            .await
            .unwrap();
        let rota = format!("/api/v1/agenda/compromissos/{h}");
        let muda = json!({ "versao": versao, "por_video": true });
        let (st, v) = b.pede(0, Recepcao, "PATCH", &rota, Some(muda)).await;
        assert_eq!((st, &v["por_video"]), (StatusCode::OK, &json!(true)), "{v}");
        assert_eq!(celular(&b, &mut cel, "/p/video", json!({})).await.1["ligado"], json!(true));

        // Amanhã: ainda não. O horário cancelado não abre mais.
        let amanha = horario(&b, 0, true, "1 day").await;
        let mut dele = link(&b, 0, amanha).await;
        let (_, v) = celular(&b, &mut dele, "/p/video", json!({})).await;
        assert_eq!((&v["janela"], v["abre_em"].is_string()), (&json!("cedo"), true), "{v}");
        assert_eq!(erro(&aceita(&b, &mut dele).await), (409, "ainda_nao"));

        // Desligou o módulo: some para os dois lados.
        sqlx::raw_sql("update modulos_clinica set estado = 'desligado'").execute(&b.dono).await.unwrap();
        b.app.esquece_modulos(b.casas[0].id).await;
        assert_eq!(celular(&b, &mut cel, "/p/video", json!({})).await.1, json!({ "ligado": false }));
        assert_eq!(b.pede(0, Recepcao, "GET", "/api/v1/videos", None).await.0, StatusCode::FORBIDDEN);
        sqlx::raw_sql("update modulos_clinica set estado = 'ligado'").execute(&b.dono).await.unwrap();
        // Estética não atende por vídeo aqui, nem com o módulo ligado.
        b.atende(&["estetica"]).await;
        assert_eq!(celular(&b, &mut cel, "/p/video", json!({})).await.1, json!({ "ligado": false }));
    }

    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn bicho_sem_consulta_presencial_pede_o_motivo(dono: PgPool) {
        let b = banca(dono).await;
        b.atende(&["veterinaria"]).await;
        let h = horario(&b, 0, true, "0 minutes").await;
        let a = atende(&b, 0, h).await;
        let rota = format!("/atendimentos/{a}/video");
        assert_eq!(erro(&equipe(&b, 0, Profissional, &rota, json!({})).await), (409, "falta_presencial"));
        let r = equipe(&b, 0, Profissional, &rota, json!({ "excecao": "ok" })).await;
        assert_eq!(erro(&r), (422, "excecao_invalida"));
        let motivo = "Enchente na cidade, sem estrada até a clínica";
        let r = equipe(&b, 0, Profissional, &rota, json!({ "excecao": motivo })).await;
        assert_eq!(r.0, 201, "{}", r.1);
        // Voltar à sala não pergunta de novo.
        assert_eq!(equipe(&b, 0, Profissional, &rota, json!({})).await.0, 200);
        let guardado: String =
            sqlx::query_scalar("select excecao from videos").fetch_one(&b.dono).await.unwrap();
        assert_eq!(guardado, motivo);
    }

    /// O banco também recusa: o sim não se reescreve, o encerrado não muda, e a sala esquecida acaba sozinha.
    #[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
    async fn o_banco_guarda_o_sim_e_fecha_a_esquecida(dono: PgPool) {
        let b = banca(dono).await;
        let h = horario(&b, 0, true, "0 minutes").await;
        let mut cel = link(&b, 0, h).await;
        celular(&b, &mut cel, "/p/chegada", json!({})).await;
        assert_eq!(aceita(&b, &mut cel).await.0, 200);
        for sql in [
            "update videos set lugar = 'Outro lugar'",
            "update videos set aceito_em = now() - interval '1 day'",
        ] {
            let e = sqlx::query(sql).execute(&b.dono).await.unwrap_err().to_string();
            assert!(e.contains("não se reescreve"), "{e}");
        }
        let fecha = async || {
            sqlx::query_scalar::<_, i64>("select fecha_videos_velhos()")
                .fetch_one(&b.app.banco)
                .await
                .unwrap()
        };
        assert_eq!(fecha().await, 0, "sala viva não se fecha");
        sqlx::raw_sql(
            "update videos set criado_em = now() - interval '3 hours', visto_paciente = now() - interval '3 hours'",
        )
        .execute(&b.dono)
        .await
        .unwrap();
        assert_eq!(fecha().await, 1);
        let e = sqlx::query("update videos set visto_paciente = now()").execute(&b.dono).await.unwrap_err();
        assert!(e.to_string().contains("encerrada não muda"), "{e}");
    }
}
