//! A Meta de mentira: o que sai, o que volta e o que a clínica decide.

use apoio::PIN;
use axum::http::StatusCode as S;
use nucleo::{Cargo, novo_id};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{Diz, Falso, Mesa, diz};

const APP: &str = "0123456789abcdef0123456789abcdef";

struct Zap {
    m: Mesa,
    f: Falso,
    /// `/chega/whatsapp_oficial/<segredo>`
    chega: String,
}

fn aceita(id: &str) -> Diz {
    Diz {
        corpo: json!({ "messaging_product": "whatsapp", "messages": [{ "id": id }] }).to_string(),
        ..diz(200)
    }
}
fn recusa(status: u16, codigo: i64) -> Diz {
    Diz { corpo: json!({ "error": { "message": "x", "code": codigo } }).to_string(), ..diz(status) }
}

impl Zap {
    async fn novo(dono: PgPool) -> Self {
        let m = Mesa::nova(dono).await;
        // De noite o banco guarda a mensagem para a manhã, e o teste roda a qualquer hora.
        m.faz("alter table mensagens disable trigger espera_a_hora").await;
        let f = Falso::novo().await;
        ligacoes::meta_de_teste(m.b.casas[0].id, format!("{}/v27.0", f.url));
        let campos = json!({ "numero_id": "106540352242922", "token": "token-secreto-da-meta", "segredo_do_app": APP, "modelo": "recado_da_clinica" });
        let v = m
            .gerencia(
                "PUT",
                "/ligacoes/whatsapp_oficial",
                json!({ "versao": 0, "campos": campos, "pin": PIN }),
            )
            .await;
        let endereco = v["chega"]["endereco"].as_str().unwrap();
        let chega = endereco[endereco.find("/chega/").unwrap()..].to_owned();
        assert_eq!(v["final"], "meta");
        Self { m, f, chega }
    }

    async fn aprova(&self, assunto: &str, assunto_id: Option<Uuid>, texto: &str) -> Uuid {
        let (id, c) = (novo_id(), &self.m.b.casas[0]);
        sqlx::query("insert into mensagens (clinica_id, id, paciente_id, texto, situacao, aprovada_por, assunto, assunto_id) values ($1, $2, $3, $4, 'aprovada', $5, $6, $7)")
            .bind(c.id)
            .bind(id)
            .bind(c.paciente)
            .bind(texto)
            .bind(c.pessoas[&Cargo::Recepcao].id)
            .bind(assunto)
            .bind(assunto_id)
            .execute(&self.m.b.dono)
            .await
            .unwrap();
        id
    }

    async fn volta(&self) -> usize {
        self.m.faz("update mensagens_fora set proxima_em = now() where situacao = 'espera'").await;
        self.m
            .faz(
                "update ligacoes_chegou set quando = quando - interval '10 minutes' where tratado_em is null",
            )
            .await;
        ligacoes::uma_volta(&self.m.b.app).await.unwrap()
    }

    async fn como_ficou(&self, id: Uuid) -> (String, Option<String>, Option<String>) {
        sqlx::query_as("select m.situacao, f.situacao, f.erro from mensagens m left join mensagens_fora f on f.mensagem_id = m.id where m.id = $1")
            .bind(id)
            .fetch_one(&self.m.b.dono)
            .await
            .unwrap()
    }

    async fn noticia(&self, valor: Value, segredo: &str) -> S {
        let mut valor = valor;
        if valor.get("metadata").is_none() {
            valor["metadata"] = json!({ "phone_number_id": "106540352242922" });
        }
        let corpo = json!({ "object": "whatsapp_business_account", "entry": [{ "changes": [{ "field": "messages", "value": valor }] }] }).to_string();
        let assina = format!("sha256={}", hmac_hex(segredo, corpo.as_bytes()));
        self.m
            .cru(
                "lumiar",
                "POST",
                &self.chega,
                corpo.into_bytes(),
                &[("x-hub-signature-256", &assina), ("content-type", "application/json")],
            )
            .await
            .0
    }

    async fn responde(&self, id: &str, texto: &str, a: &str) {
        let v = json!({ "messages": [{ "from": "5511900000001", "id": id, "timestamp": time::OffsetDateTime::now_utc().unix_timestamp().to_string(),
            "type": "text", "text": { "body": texto }, "context": { "id": a } }] });
        assert_eq!(self.noticia(v, APP).await, S::OK);
        self.volta().await;
    }
}

fn hmac_hex(segredo: &str, corpo: &[u8]) -> String {
    use hmac::{Hmac, KeyInit as _, Mac as _};
    let mut m = Hmac::<sha2::Sha256>::new_from_slice(segredo.as_bytes()).unwrap();
    m.update(corpo);
    m.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_segredo_fica_no_cofre_e_o_testar_so_pergunta(dono: PgPool) {
    let z = Zap::novo(dono).await;
    let guardado: String =
        sqlx::query_scalar("select to_jsonb(l)::text from ligacoes l").fetch_one(&z.m.b.dono).await.unwrap();
    assert!(
        !guardado.contains("token-secreto")
            && !guardado.contains(APP)
            && !guardado.contains(z.chega.rsplit('/').next().unwrap())
    );
    let lista = z.m.gerencia("GET", "/ligacoes", Value::Null).await;
    let l =
        lista["itens"].as_array().unwrap().iter().find(|l| l["id"] == "whatsapp_oficial").unwrap().clone();
    assert_eq!(
        (&l["estado"], &l["final"], &l["campos"]["numero_id"]),
        (&json!("ligada"), &json!("meta"), &json!("106540352242922"))
    );
    assert!(!lista.to_string().contains("token-secreto"));

    z.f.responde([
        Diz {
            corpo: json!({ "verified_name": "Clínica Lumiar", "display_phone_number": "+55 11 5555-0000" })
                .to_string(),
            ..diz(200)
        },
        recusa(401, 190),
    ]);
    let t = z.m.gerencia("POST", "/ligacoes/whatsapp_oficial/testar", Value::Null).await;
    assert_eq!(
        (&t["certo"], &t["passos"][0]["texto"], &t["passos"][1]["certo"]),
        (&json!(true), &json!("Fala como Clínica Lumiar, +55 11 5555-0000."), &json!(false))
    );
    let veio = z.f.tira();
    assert_eq!(veio[0].rota, "GET /v27.0/106540352242922?fields=verified_name,display_phone_number");
    assert_eq!(veio[0].h("authorization"), "Bearer token-secreto-da-meta");
    let t = z.m.gerencia("POST", "/ligacoes/whatsapp_oficial/testar", Value::Null).await;
    assert_eq!((&t["certo"], t["texto"].as_str().unwrap().contains("token não vale")), (&json!(false), true));

    // Trocar sem mandar o segredo fica com o de antes, e o endereço da Meta não muda.
    let v =
        z.m.gerencia(
            "PUT",
            "/ligacoes/whatsapp_oficial",
            json!({ "versao": 1, "campos": { "numero_id": "106540352242922" }, "pin": PIN }),
        )
        .await;
    assert_eq!((&v["chega"], &v["versao"]), (&Value::Null, &json!(2)));
    let velha =
        z.m.b
            .pede(
                0,
                Cargo::Gerencia,
                "PUT",
                "/ligacoes/whatsapp_oficial",
                Some(json!({ "versao": 1, "campos": { "numero_id": "106540352242922" }, "pin": PIN })),
            )
            .await;
    assert_eq!(velha.1["erro"]["codigo"], "versao_antiga");
    // A vizinha não tem nada ligado, e não alcança esta.
    assert_eq!(
        z.m.b
            .pede(
                1,
                Cargo::Gerencia,
                "POST",
                "/ligacoes/whatsapp_oficial/desligar",
                Some(json!({ "versao": 2 }))
            )
            .await
            .0,
        S::NOT_FOUND
    );
    for (metodo, rota) in [
        ("PUT", "/ligacoes/whatsapp_oficial"),
        ("POST", "/ligacoes/whatsapp_oficial/desligar"),
        ("POST", "/ligacoes/whatsapp_oficial/testar"),
    ] {
        let corpo = Some(json!({ "versao": 2, "campos": {}, "pin": PIN }));
        let corpo = if rota.ends_with("ficial") { corpo } else { Some(json!({ "versao": 2 })) };
        assert_eq!(z.m.b.pede(0, Cargo::Recepcao, metodo, rota, corpo).await.0, S::FORBIDDEN, "{rota}");
    }
    z.m.gerencia("POST", "/ligacoes/whatsapp_oficial/desligar", json!({ "versao": 2 })).await;
    assert_eq!(
        z.m.num(
            "select count(*) from ligacoes where not ligada and segredos is null and chega_resumo is null"
        )
        .await,
        1
    );
    assert_eq!(z.noticia(json!({}), APP).await, S::NOT_FOUND, "o endereço antigo morre junto");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_mensagem_aprovada_sai_e_a_entrega_volta(dono: PgPool) {
    let z = Zap::novo(dono).await;
    let id = z.aprova("lembrete", None, "Oi, Nair.\n\nAmanhã às 9h.").await;
    z.f.responde([aceita("wamid.A")]);
    z.volta().await;
    let l = z.f.tira();
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].rota, "POST /v27.0/106540352242922/messages");
    let v = l[0].json();
    // A pessoa não escreveu nas últimas 24 horas: só modelo, e o texto numa linha.
    assert_eq!(
        (&v["to"], &v["type"], &v["template"]["name"], &v["template"]["language"]["code"]),
        (&json!("+5511900000001"), &json!("template"), &json!("recado_da_clinica"), &json!("pt_BR"))
    );
    assert_eq!(v["template"]["components"][0]["parameters"][0]["text"], "Oi, Nair. Amanhã às 9h.");
    assert_eq!(z.como_ficou(id).await, ("enviada".into(), Some("saiu".into()), None));
    z.volta().await;
    assert!(z.f.tira().is_empty(), "uma vez só");

    let situacao = |s: &str| json!({ "statuses": [{ "id": "wamid.A", "status": s, "timestamp": "1700000000", "recipient_id": "5511900000001" }] });
    for (s, fica) in [("read", "lida"), ("delivered", "lida")] {
        assert_eq!(z.noticia(situacao(s), APP).await, S::OK);
        assert_eq!(z.noticia(situacao(s), APP).await, S::OK, "a mesma notícia de novo não pesa");
        z.volta().await;
        assert_eq!(z.como_ficou(id).await.1.as_deref(), Some(fica), "{s}");
    }
    assert_eq!(
        z.m.num("select count(*) from ligacoes_chegou where veio is not null").await,
        0,
        "tratado, o que veio sai"
    );

    // Respondeu: agora dá para escrever livre por 24 horas.
    z.responde("wamid.R", "Que horas mesmo?", "wamid.A").await;
    let id = z.aprova("resposta", None, "Às 9h.\nAté amanhã.").await;
    z.f.responde([aceita("wamid.B")]);
    z.volta().await;
    let v = z.f.tira()[0].json();
    assert_eq!((&v["type"], &v["text"]["body"]), (&json!("text"), &json!("Às 9h.\nAté amanhã.")));
    let falhou = json!({ "statuses": [{ "id": "wamid.B", "status": "failed", "errors": [{ "code": 131_026, "title": "x" }] }] });
    z.noticia(falhou, APP).await;
    z.volta().await;
    assert_eq!(
        z.como_ficou(id).await,
        ("falhou".into(), Some("falhou".into()), Some("Este telefone não recebe pelo WhatsApp.".into()))
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn na_duvida_nao_manda_de_novo(dono: PgPool) {
    let z = Zap::novo(dono).await;
    // Cheio agora: espera e tenta. Recusado de verdade: para e diz por quê.
    let id = z.aprova("lembrete", None, "Oi").await;
    z.f.responde([recusa(429, 130_429), recusa(503, 2), aceita("wamid.A")]);
    for fica in ["aprovada", "aprovada", "enviada"] {
        z.volta().await;
        assert_eq!(z.como_ficou(id).await.0, fica);
    }
    let id = z.aprova("lembrete", None, "Oi").await;
    z.f.responde([recusa(400, 132_001)]);
    z.volta().await;
    assert_eq!(
        z.como_ficou(id).await,
        (
            "falhou".into(),
            Some("falhou".into()),
            Some("O modelo não existe, não foi aprovado ou está em outro idioma.".into())
        )
    );
    // O servidor caiu depois de mandar: pode ter chegado, então quem decide é gente.
    let id = z.aprova("lembrete", None, "Oi").await;
    z.f.tira();
    sqlx::query("insert into mensagens_fora (clinica_id, mensagem_id, situacao, mandando_ate) values ($1, $2, 'mandando', now() - interval '1 second')")
        .bind(z.m.b.casas[0].id)
        .bind(id)
        .execute(&z.m.b.dono)
        .await
        .unwrap();
    z.volta().await;
    assert!(z.f.tira().is_empty());
    assert_eq!(z.como_ficou(id).await.0, "falhou");
    // Sem modelo e sem conversa, nem tenta.
    z.m.gerencia(
        "PUT",
        "/ligacoes/whatsapp_oficial",
        json!({ "versao": 1, "campos": { "numero_id": "106540352242922" }, "pin": PIN }),
    )
    .await;
    let id = z.aprova("lembrete", None, "Oi").await;
    z.volta().await;
    assert!(z.f.tira().is_empty());
    assert!(z.como_ficou(id).await.2.unwrap().contains("modelo aprovado"));
}

/// O teto do mês segura a campanha, que é em massa e espera. O recado para uma pessoa sai do mesmo jeito.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn acabou_o_mes_e_so_a_campanha_espera(dono: PgPool) {
    let z = Zap::novo(dono).await;
    z.m.faz("update planos set limites = limites || '{\"mensagens_mes\": 1}' where id = 'essencial'").await;
    z.m.faz("insert into contratos (clinica_id, plano_id, responsavel) select id, 'essencial', 'Sofia Lins' from clinicas where slug = 'lumiar'").await;
    let um = z.aprova("lembrete", None, "Oi").await;
    z.f.responde([aceita("wamid.1"), aceita("wamid.2")]);
    z.volta().await;
    assert_eq!(z.como_ficou(um).await.0, "enviada");
    let campanha = z.aprova("campanha", None, "Venha").await;
    z.volta().await;
    assert_eq!(z.como_ficou(campanha).await.1.as_deref(), Some("espera"));
    let recado = z.aprova("lembrete", None, "Seu exame é amanhã").await;
    z.volta().await;
    assert_eq!(z.como_ficou(recado).await.0, "enviada");
    assert_eq!(z.f.tira().len(), 2);
}

/// A fila é de todas as clínicas: quem está com a ligação parada espera de lado.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn clinica_parada_nao_segura_a_fila_das_outras(dono: PgPool) {
    let z = Zap::novo(dono).await;
    // A vizinha tem vinte aprovadas mais antigas e a ligação feita. O segredo dela não abre, e o módulo está desligado.
    z.m.faz(
        "insert into ligacoes (clinica_id, ligacao, campos, segredos, ligada, chega_resumo) \
         select (select id from clinicas where slug = 'aroeira'), ligacao, campos, segredos, true, sha256('outro') from ligacoes",
    )
    .await;
    z.m.faz(
        "insert into mensagens (clinica_id, id, paciente_id, texto, situacao, assunto, sair_em) \
         select p.clinica_id, gen_random_uuid(), p.id, 'Oi', 'aprovada', 'lembrete', now() - interval '1 hour' \
         from pacientes p join clinicas c on c.id = p.clinica_id and c.slug = 'aroeira', generate_series(1, 20)",
    )
    .await;
    for modulo in ["desligado", "ligado"] {
        let muda = format!(
            "update modulos_clinica set estado = '{modulo}' where modulo = 'api' \
             and clinica_id = (select id from clinicas where slug = 'aroeira')"
        );
        z.m.faz(&muda).await;
        z.m.b.app.esquece_modulos(z.m.b.casas[1].id).await;
        z.m.faz("delete from mensagens_fora where situacao = 'espera'").await;
        let id = z.aprova("lembrete", None, "Oi, Nair").await;
        z.f.responde([aceita(&format!("wamid.{modulo}"))]);
        for _ in 0..3 {
            ligacoes::uma_volta(&z.m.b.app).await.unwrap();
        }
        assert_eq!(z.como_ficou(id).await.0, "enviada", "{modulo}");
        let na_vizinha = "select count(*) from mensagens m join mensagens_fora f on f.mensagem_id = m.id \
                          where m.situacao = 'aprovada' and f.situacao = 'espera' and f.proxima_em > now()";
        assert_eq!(z.m.num(na_vizinha).await, 20, "as dela continuam aprovadas, esperando");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_responde_sair_nao_recebe_mais_campanha(dono: PgPool) {
    let z = Zap::novo(dono).await;
    let (um, dois) = (z.aprova("campanha", None, "Venha").await, z.aprova("campanha", None, "Venha").await);
    z.f.responde([aceita("wamid.A")]);
    z.m.faz("update mensagens set sair_em = now() + interval '1 day' where assunto = 'campanha' and id <> (select min(id::text)::uuid from mensagens)").await;
    z.volta().await;
    assert_eq!(z.como_ficou(um).await.0, "enviada");
    z.responde("wamid.R1", "Vou sair agora, depois respondo", "wamid.A").await;
    let nao = "select count(*) from consentimentos where finalidade = 'campanhas' and not aceita and usuario_id is null";
    assert_eq!(z.m.num(nao).await, 0, "é conversa");
    z.responde("wamid.R2", "SAIR.", "wamid.A").await;
    z.responde("wamid.R2", "SAIR.", "wamid.A").await;
    assert_eq!(z.m.num(nao).await, 1, "uma vez só");
    assert_eq!(z.como_ficou(dois).await.0, "cancelada");
    // O recado da consulta continua indo.
    let recado = z.aprova("lembrete", None, "Seu exame é amanhã").await;
    z.f.responde([aceita("wamid.B")]);
    z.volta().await;
    assert_eq!(z.como_ficou(recado).await.0, "enviada");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sim_retirado_depois_de_aprovar_vale(dono: PgPool) {
    let z = Zap::novo(dono).await;
    let id = z.aprova("lembrete", None, "Oi").await;
    z.m.faz(
        "insert into consentimentos (clinica_id, id, paciente_id, finalidade, aceita, origem) \
         select clinica_id, gen_random_uuid(), paciente_id, 'mensagens', false, 'no balcão' from mensagens",
    )
    .await;
    z.volta().await;
    assert!(z.f.tira().is_empty());
    let (situacao, _, erro) = z.como_ficou(id).await;
    assert_eq!((situacao.as_str(), erro.unwrap().contains("não receber")), ("falhou", true));
}

/// A campanha foi aprovada, e a família avisou antes de ela sair: o convite não vai.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_faleceu_nao_recebe_convite(dono: PgPool) {
    let z = Zap::novo(dono).await;
    let (convite, recado) =
        (z.aprova("campanha", None, "Venha").await, z.aprova("aviso", None, "Sentimos muito.").await);
    z.m.faz(
        "insert into pacientes_ficha (clinica_id, paciente_id, falecido_em) \
         select distinct clinica_id, paciente_id, current_date - 1 from mensagens",
    )
    .await;
    z.f.responde([aceita("wamid.A")]);
    z.volta().await;
    assert_eq!(z.como_ficou(recado).await.0, "enviada", "o que a equipe escreveu à mão sai");
    let (situacao, _, erro) = z.como_ficou(convite).await;
    assert_eq!((situacao.as_str(), erro.unwrap_or_default().contains("faleceu")), ("falhou", true));
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_porta_so_abre_para_quem_assina(dono: PgPool) {
    let z = Zap::novo(dono).await;
    let v = json!({ "statuses": [{ "id": "wamid.A", "status": "read" }] });
    assert_eq!(z.noticia(v.clone(), "outro segredo qualquer").await, S::UNAUTHORIZED);
    let semn = z.m.cru("lumiar", "POST", &z.chega, b"{}".to_vec(), &[]).await.0;
    assert_eq!(semn, S::UNAUTHORIZED);
    let assinado = |rota: String, slug: &'static str| {
        let (m, a) = (&z.m, format!("sha256={}", hmac_hex(APP, b"{}")));
        async move { m.cru(slug, "POST", &rota, b"{}".to_vec(), &[("x-hub-signature-256", &a)]).await.0 }
    };
    assert_eq!(assinado(z.chega.clone(), "lumiar").await, S::OK);
    assert_eq!(assinado(z.chega.clone(), "aroeira").await, S::NOT_FOUND, "o endereço é de uma clínica só");
    assert_eq!(assinado(format!("/chega/whatsapp_oficial/{}", "a".repeat(64)), "lumiar").await, S::NOT_FOUND);
    assert_eq!(assinado(z.chega.replace("whatsapp_oficial", "banco"), "lumiar").await, S::NOT_FOUND);
    // Outro número do mesmo aplicativo: aceita e larga.
    let outro = json!({ "metadata": { "phone_number_id": "999" }, "statuses": [{ "id": "wamid.X", "status": "read" }] });
    assert_eq!(z.noticia(outro, APP).await, S::OK);
    assert_eq!(z.m.num("select count(*) from ligacoes_chegou").await, 0);

    let segredo = z.chega.rsplit('/').next().unwrap().to_owned();
    let pergunta =
        |t: &str| format!("{}?hub.mode=subscribe&hub.verify_token={t}&hub.challenge=1158201444", z.chega);
    let (st, _, b) = z.m.cru("lumiar", "GET", &pergunta(&segredo), vec![], &[]).await;
    assert_eq!((st, b.as_slice()), (S::OK, b"1158201444".as_slice()));
    assert_eq!(z.m.cru("lumiar", "GET", &pergunta("errado"), vec![], &[]).await.0, S::FORBIDDEN);

    z.m.faz(
        "insert into ligacoes_paradas (ligacao, motivo) values ('whatsapp_oficial', 'Conferindo um defeito')",
    )
    .await;
    assert_eq!(z.noticia(v, APP).await, S::SERVICE_UNAVAILABLE, "a Meta guarda e tenta depois");
    z.m.faz("delete from ligacoes_paradas").await;
    z.m.modulo("api", "desligado").await;
    assert_eq!(assinado(z.chega.clone(), "lumiar").await, S::NOT_FOUND);
}

/// "Confirmo" não mexe na agenda: vira sugestão, e uma pessoa decide.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_resposta_sugere_e_a_pessoa_decide(dono: PgPool) {
    let z = Zap::novo(dono).await;
    let (a, b) = (z.m.marca(2, 9).await, z.m.marca(3, 9).await);
    let do_segundo = b["id"].as_str().unwrap().parse().unwrap();
    z.aprova("lembrete", Some(do_segundo), "Você vem?").await;
    z.f.responde([aceita("wamid.A")]);
    z.volta().await;
    z.responde("wamid.R1", "Confirmo", "wamid.A").await;
    assert_eq!(z.m.num("select count(*) from compromissos where situacao = 'confirmado'").await, 0);
    let l = z.m.b.pede(0, Cargo::Recepcao, "GET", "/ligacoes/entrada", None).await.1;
    let r = &l["itens"][0];
    assert_eq!(
        (&r["texto"], &r["sugere"], &r["sugestao"], &r["horario"]["id"]),
        (&json!("Confirmo"), &json!("confirmar"), &json!("aberta"), &b["id"])
    );
    assert_eq!((&r["pacientes"][0]["nome"], &r["lida"]), (&json!("Nair Coelho"), &json!(false)));
    let id = r["id"].as_str().unwrap().to_owned();
    let vai = |o: &str| format!("/ligacoes/sugestoes/{id}/{o}");
    for o in ["aceitar", "recusar"] {
        assert_eq!(z.m.b.pede(1, Cargo::Recepcao, "POST", &vai(o), None).await.0, S::NOT_FOUND);
        assert_eq!(z.m.b.pede(0, Cargo::Financeiro, "POST", &vai(o), None).await.0, S::FORBIDDEN);
    }
    assert_eq!(
        z.m.b.pede(1, Cargo::Recepcao, "POST", &format!("/ligacoes/entrada/{id}/lida"), None).await.0,
        S::NOT_FOUND
    );
    assert_eq!(z.m.b.pede(0, Cargo::Financeiro, "GET", "/ligacoes/entrada", None).await.0, S::FORBIDDEN);
    // Ter lido não se desfaz: por isso a leitura vem antes da conta de ida e volta.
    let (st, v) = z.m.b.pede(0, Cargo::Recepcao, "POST", &format!("/ligacoes/entrada/{id}/lida"), None).await;
    assert!(st.is_success(), "{v}");
    z.m.b.vai_e_volta(Cargo::Recepcao, "POST", &vai("recusar"), json!({})).await;
    let (feito, _) = z.m.b.vai_e_volta(Cargo::Recepcao, "POST", &vai("aceitar"), json!({})).await;
    assert_eq!(
        (&feito["horario"]["situacao"], &feito["sugestao"], &feito["lida"]),
        (&json!("confirmado"), &json!("aceita"), &json!(true))
    );
    assert_eq!(z.m.b.pede(0, Cargo::Recepcao, "POST", &vai("aceitar"), None).await.0, S::OK);
    let r = z.m.b.pede(0, Cargo::Recepcao, "POST", &vai("recusar"), None).await;
    assert_eq!((r.0, &r.1["erro"]["codigo"]), (S::CONFLICT, &json!("ja_decidida")));

    // Sem dizer a qual responde e com dois horários, não adivinha. Frase comprida também não vira sugestão.
    z.responde("wamid.R2", "não vou poder", "wamid.outra").await;
    assert_eq!(
        z.m.num("select count(*) from mensagens_recebidas where fora_id = 'wamid.R2' and sugestao is null")
            .await,
        1
    );
    z.m.anda(&a, "cancelado").await;
    z.responde("wamid.R3", "Não vou poder", "wamid.outra").await;
    let id: Uuid = sqlx::query_scalar("select id from mensagens_recebidas where fora_id = 'wamid.R3' and sugestao = 'aberta' and sugere = 'desmarcar'")
        .fetch_one(&z.m.b.dono)
        .await
        .unwrap();
    // A equipe mexeu antes: a sugestão velha não passa por cima.
    sqlx::query("update compromissos set situacao = 'chegou', versao = versao + 1 where id = $1")
        .bind(do_segundo)
        .execute(&z.m.b.dono)
        .await
        .unwrap();
    let r = z.m.b.pede(0, Cargo::Recepcao, "POST", &format!("/ligacoes/sugestoes/{id}/aceitar"), None).await;
    assert_eq!((r.0, &r.1["erro"]["codigo"]), (S::CONFLICT, &json!("mudou")));
    // A mesma resposta duas vezes é uma só.
    z.responde("wamid.R3", "Não vou poder", "wamid.outra").await;
    assert_eq!(z.m.num("select count(*) from mensagens_recebidas").await, 3);
}

/// De quem é a resposta: o mesmo telefone escrito de qualquer jeito, todas as fichas que o dividem, e mais ninguém.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_caixa_diz_de_quem_e_o_telefone(dono: PgPool) {
    let m = Mesa::nova(dono).await;
    m.modulo("api", "ligado").await;
    let (casa, vizinha) = (m.b.casas[0].id, m.b.casas[1].id);
    let ficha = async |clinica: Uuid, nome: &str, fone: Option<&str>| {
        let id = novo_id();
        sqlx::query("insert into pacientes (clinica_id, id, nome, telefone) values ($1, $2, $3, $4)")
            .bind(clinica)
            .bind(id)
            .bind(nome)
            .bind(fone)
            .execute(&m.b.dono)
            .await
            .unwrap();
        id
    };
    ficha(casa, "Ana Com Nove", Some("(11) 98765-4321")).await;
    ficha(casa, "Bia Sem Nove", Some("11 8765-4321")).await;
    ficha(casa, "Caio Com País", Some("+55 11 98765-4321")).await;
    ficha(casa, "Davi Sem DDD", Some("98765-4321")).await;
    ficha(casa, "Eva De Outro DDD", Some("(21) 98765-4321")).await;
    ficha(casa, "Ivo Do Mesmo Final", Some("(11) 91234-4321")).await;
    ficha(casa, "Sem Telefone", None).await;
    ficha(vizinha, "Vizinha Com O Mesmo", Some("(11) 98765-4321")).await;
    // Ficha juntada a outra responde por ela. Quem mudou de telefone sai do antigo.
    let fica = ficha(casa, "Lia Prado", Some("(31) 97777-0001")).await;
    let velha = ficha(casa, "Lia Repetida", Some("(31) 97777-0001")).await;
    sqlx::query("update pacientes set junto_de = $2 where id = $1")
        .bind(velha)
        .bind(fica)
        .execute(&m.b.dono)
        .await
        .unwrap();
    let mudou = ficha(casa, "Nina Mudou", Some("(31) 97777-0001")).await;
    sqlx::query("update pacientes set telefone = '(31) 97777-0002' where id = $1")
        .bind(mudou)
        .execute(&m.b.dono)
        .await
        .unwrap();
    // O telefone do animal é o do tutor, e muda com ele.
    let (tutor, thor, luna) = (novo_id(), ficha(casa, "Thor", None).await, ficha(casa, "Luna", None).await);
    sqlx::query(
        "with t as (insert into tutores (clinica_id, id, nome, telefone) values ($1, $2, 'Raul Dono', '(41) 96666-0001') returning id) \
         insert into animais (clinica_id, paciente_id, tutor_id, especie) select $1, x, $2, 'cao' from t, unnest($3::uuid[]) x",
    )
    .bind(casa)
    .bind(tutor)
    .bind(vec![thor, luna])
    .execute(&m.b.dono)
    .await
    .unwrap();
    sqlx::query("update tutores set telefone = '(41) 96666-0002' where id = $1")
        .bind(tutor)
        .execute(&m.b.dono)
        .await
        .unwrap();

    let dos_quatro = ["Ana Com Nove", "Bia Sem Nove", "Caio Com País", "Davi Sem DDD"];
    let casos: [(&str, &[&str]); 9] = [
        ("5511987654321", &dos_quatro),
        ("11987654321", &dos_quatro),
        ("551187654321", &dos_quatro),
        ("87654321", &["Ana Com Nove", "Bia Sem Nove", "Caio Com País", "Davi Sem DDD", "Eva De Outro DDD"]),
        ("5521987654321", &["Davi Sem DDD", "Eva De Outro DDD"]),
        ("5531977770001", &["Lia Prado"]),
        ("5531977770002", &["Nina Mudou"]),
        ("5541966660001", &[]),
        ("5541966660002", &["Thor", "Luna"]),
    ];
    for (i, (fone, _)) in casos.iter().enumerate() {
        sqlx::query("insert into mensagens_recebidas (clinica_id, id, fora_id, telefone, texto, quando) values ($1, $2, $3, $4, 'Oi', now())")
            .bind(casa)
            .bind(novo_id())
            .bind(format!("wamid.T{i}"))
            .bind(*fone)
            .execute(&m.b.dono)
            .await
            .unwrap();
    }
    let (st, v) = m.b.pede(0, Cargo::Recepcao, "GET", "/ligacoes/entrada", None).await;
    assert_eq!(st, S::OK, "{v}");
    let vieram = v["itens"].as_array().unwrap();
    assert_eq!(vieram.len(), casos.len());
    for (r, (fone, nomes)) in vieram.iter().rev().zip(casos) {
        let quem: Vec<&str> =
            r["pacientes"].as_array().unwrap().iter().map(|p| p["nome"].as_str().unwrap()).collect();
        assert_eq!((r["telefone"].as_str(), quem.as_slice()), (Some(fone), nomes));
    }
}
