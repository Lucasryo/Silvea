//! A senha dada por outra pessoa abre a conta, e não a identidade de quem atende.
#![allow(clippy::unwrap_used)]
use apoio::{Banca, PIN};
use axum::{http::StatusCode as S, routing::get};
use nucleo::{
    Cargo, Erro, Permissao,
    correio::resume_codigo,
    senha,
    sessao::{Quem, novo_token},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const MINHA: &str = "ponte de madeira";

struct Cena {
    b: Banca,
    medica: Uuid,
}

fn codigo(v: &Value) -> &str {
    v["erro"]["codigo"].as_str().unwrap_or("")
}

async fn prontuario(Quem(s): Quem) -> Result<&'static str, Erro> {
    s.exige(Permissao::VerProntuario)?;
    s.exige_profissional().map(|_| "1")
}
async fn dia(Quem(s): Quem) -> Result<&'static str, Erro> {
    s.exige(Permissao::VerAgenda).map(|()| "1")
}

impl Cena {
    async fn nova(dono: PgPool) -> Self {
        let b = Banca::com_motor(
            dono,
            identidade::rotas()
                .merge(identidade::rota_de_entrar())
                .route("/prontuario", get(prontuario))
                .route("/dia", get(dia)),
            identidade::area(),
        )
        .await;
        let h = senha::embaralha(MINHA.into()).await.unwrap();
        sqlx::query("update usuarios set senha_hash = $1").bind(h).execute(&b.dono).await.unwrap();
        let medica = b.casas[0].pessoas[&Cargo::Profissional].id;
        Self { b, medica }
    }
    async fn roda(&self, sql: &'static str) {
        sqlx::query(sql).bind(self.medica).execute(&self.b.dono).await.unwrap();
    }
    /// A gerência dá uma senha, e alguém entra com ela e escolhe outra.
    async fn com_a_provisoria(&self) -> String {
        let rota = format!("/equipe/{}/senha", self.medica);
        let c = json!({ "pin": PIN, "senha": "lagoa clara 82", "motivo": "esqueceu a senha" });
        assert_eq!(self.b.pede(0, Cargo::Gerencia, "POST", &rota, Some(c)).await.0, S::NO_CONTENT);
        let t = self.tela().await;
        let troca = json!({ "atual": "lagoa clara 82", "nova": MINHA });
        assert_eq!(self.de(&t, "PUT", "/eu/senha", Some(troca)).await.0, S::NO_CONTENT);
        t
    }
    async fn tela(&self) -> String {
        let (t, r) = novo_token().unwrap();
        sqlx::query("insert into sessoes (clinica_id, token_hash, usuario_id, expira_em) values ($1, $2, $3, now() + interval '9 hours')")
            .bind(self.b.casas[0].id).bind(r.as_slice()).bind(self.medica).execute(&self.b.dono).await.unwrap();
        t
    }
    async fn de(&self, t: &str, m: &str, rota: &str, c: Option<Value>) -> (S, Value) {
        self.b.pede_com("lumiar", Some(t), m, rota, c).await
    }
    async fn troca_pin(&self, t: &str) -> (S, String) {
        let (s, v) = self.de(t, "PUT", "/eu/pin", Some(json!({ "senha": MINHA, "pin": "8642" }))).await;
        (s, codigo(&v).to_owned())
    }
    /// O código que o carteiro mandaria.
    async fn chega_o_codigo(&self) {
        sqlx::query("insert into correio (clinica_id, usuario_id, tipo, email, situacao, resumo, expira_em) \
             select clinica_id, id, 'confirma', email, 'saiu', $2, now() + interval '10 minutes' from usuarios where id = $1 \
             on conflict (clinica_id, usuario_id, tipo) do update set resumo = excluded.resumo, expira_em = excluded.expira_em, erros = 0")
            .bind(self.medica).bind(resume_codigo(self.medica, "123456").as_slice()).execute(&self.b.dono).await.unwrap();
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn senha_de_outra_pessoa_nao_troca_o_pin_de_quem_assina(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let t = c.com_a_provisoria().await;
    assert_eq!(c.troca_pin(&t).await, (S::FORBIDDEN, "prove_que_e_voce".into()));
    let certo: Option<String> = sqlx::query_scalar("select pin_hash from usuarios where id = $1")
        .bind(c.medica)
        .fetch_one(&c.b.dono)
        .await
        .unwrap();
    assert!(senha::confere(PIN.into(), certo).await.unwrap(), "o PIN é o de antes");
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["prova"], "falta");
    let (_, p) = c.de(&t, "GET", "/eu/prova", None).await;
    assert_eq!(
        (&p["por"], &p["pin"], &p["email"], &p["fator"]),
        (&json!("Gerencia"), &json!(true), &json!(null), &json!(false))
    );
    // O PIN de antes é a prova, aqui ou ao assinar qualquer coisa.
    assert_eq!(
        c.de(&t, "POST", "/eu/prova", Some(json!({ "pin": "0000" }))).await.0,
        S::UNPROCESSABLE_ENTITY
    );
    assert_eq!(c.de(&t, "POST", "/eu/conferir", Some(json!({ "pin": PIN }))).await.0, S::NO_CONTENT);
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["prova"], Value::Null);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn trocar_o_pin_pede_o_de_antes(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let t = c.tela().await;
    assert_eq!(c.troca_pin(&t).await, (S::UNPROCESSABLE_ENTITY, "falta_pin_antigo".into()));
    let com = |antigo: &str| Some(json!({ "senha": MINHA, "pin": "8642", "pin_antigo": antigo }));
    assert_eq!(codigo(&c.de(&t, "PUT", "/eu/pin", com("0000")).await.1), "pin_errado");
    assert_eq!(c.de(&t, "PUT", "/eu/pin", com(PIN)).await.0, S::NO_CONTENT);
    // Quem nunca teve PIN cria o primeiro sem nada a mais: é o dia um de quem trabalha sozinho.
    c.roda("update usuarios set pin_hash = null where id = $1").await;
    assert_eq!(c.troca_pin(&t).await.0, S::NO_CONTENT);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn prova_com_o_codigo_do_email_que_ja_era_dela(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let confirma = "insert into emails_confirmados (clinica_id, usuario_id, email, confirmado_em) \
         select clinica_id, id, email, now() - interval '3 days' from usuarios where id = $1";
    c.roda(confirma).await;
    let t = c.com_a_provisoria().await;
    assert!(c.de(&t, "GET", "/eu/prova", None).await.1["email"].as_str().unwrap().starts_with("p***@"));
    c.chega_o_codigo().await;
    let prova = async |n: &str| c.de(&t, "POST", "/eu/prova", Some(json!({ "email": n }))).await;
    assert_eq!(codigo(&prova("000000").await.1), "codigo_errado");
    assert_eq!(c.troca_pin(&t).await.0, S::FORBIDDEN);
    assert_eq!(prova("123 456").await.0, S::NO_CONTENT);
    // A prova vale nesta tela, e em nenhuma outra.
    let outra = c.tela().await;
    assert_eq!(c.troca_pin(&outra).await.1, "falta_pin_antigo");
    assert_eq!(c.troca_pin(&t).await.0, S::NO_CONTENT);
    // Gasta a prova: o segundo PIN pede outra.
    assert_eq!(c.troca_pin(&t).await.1, "falta_pin_antigo");

    // E-mail confirmado depois da senha de outra pessoa não prova nada: pode ser de quem entrou com ela.
    c.roda("delete from emails_confirmados where usuario_id = $1").await;
    let t = c.com_a_provisoria().await;
    c.roda("insert into emails_confirmados (clinica_id, usuario_id, email) select clinica_id, id, email from usuarios where id = $1").await;
    c.chega_o_codigo().await;
    let (_, v) = c.de(&t, "POST", "/eu/prova", Some(json!({ "email": "123456" }))).await;
    assert_eq!(codigo(&v), "sem_este_meio");
    assert_eq!(c.troca_pin(&t).await.0, S::FORBIDDEN);
}

/// Sem o PIN, sem e-mail e sem segundo fator ainda há saída: três dias de espera, com todos avisados.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn sem_nenhum_meio_espera_tres_dias_com_aviso_a_todos(dono: PgPool) {
    let c = Cena::nova(dono).await;
    // A enfermeira também atende: fica sabendo.
    c.roda("insert into profissionais (clinica_id, id, usuario_id, nome, curto, ordem) select clinica_id, gen_random_uuid(), id, 'Paula Reis', 'Paula', 9 from usuarios \
        where cargo = 'Enfermagem' and clinica_id = (select clinica_id from usuarios where id = $1)").await;
    let t = c.com_a_provisoria().await;
    assert_eq!(c.de(&t, "GET", "/eu/prova", None).await.1["espera_horas"], 72);
    let (s, v) = c.de(&t, "POST", "/eu/prova/esperar", None).await;
    assert_eq!(s, S::OK, "{v}");
    let ate = v["libera_em"].clone();
    let falta: f64 = sqlx::query_scalar("select (extract(epoch from libera_em - now()) / 3600)::float8 from provas_pendentes where usuario_id = $1")
        .bind(c.medica).fetch_one(&c.b.dono).await.unwrap();
    assert!((71.9..=72.0).contains(&falta), "{falta}");
    assert_eq!(
        c.de(&t, "POST", "/eu/prova/esperar", None).await.1["libera_em"],
        ate,
        "pedir de novo não muda o dia"
    );
    assert_eq!(c.troca_pin(&t).await.0, S::FORBIDDEN, "esperar não é provar");
    let conta = async |sql: &'static str| {
        sqlx::query_scalar::<_, i64>(sql).bind(c.medica).fetch_one(&c.b.dono).await.unwrap()
    };
    assert_eq!(
        conta("select count(*) from avisos_da_conta where tipo = 'prova_espera' and usuario_id = $1").await,
        1
    );
    assert_eq!(
        conta("select count(*) from avisos_da_conta where tipo = 'prova_de_outro' and usuario_id <> $1")
            .await,
        2,
        "a gerência e quem mais atende"
    );
    assert_eq!(
        conta("select count(*) from correio_avisos where tipo = 'prova_espera' and usuario_id = $1").await,
        1,
        "sai mesmo sem confirmar"
    );
    assert_eq!(conta("select count(*) from auditoria where acao = 'pediu_espera' and alvo_id = $1").await, 1);

    let espera = async |t: &str| {
        let l = c.de(t, "GET", "/eu/avisos", None).await.1["itens"].clone();
        l.as_array().unwrap().iter().find(|a| a["tipo"] == "prova_espera").unwrap()["acabou"].clone()
    };
    assert_eq!(espera(&t).await, false);

    // Outra senha de outra pessoa zera a espera, e o aviso dela para de dizer quando vale.
    let t = c.com_a_provisoria().await;
    assert_eq!(espera(&t).await, true);
    assert_eq!(c.de(&t, "GET", "/eu/prova", None).await.1["libera_em"], Value::Null);
    c.de(&t, "POST", "/eu/prova/esperar", None).await;
    c.roda("update provas_pendentes set libera_em = now() - interval '1 minute' where usuario_id = $1").await;
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["prova"], "livre");
    assert_eq!(c.troca_pin(&t).await.0, S::NO_CONTENT);
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["prova"], Value::Null);
}

/// Conta que nunca teve PIN não espera nada que já não fosse dela: o primeiro PIN sai na hora.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn conta_nova_cria_o_primeiro_pin_sem_espera(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.roda("update usuarios set pin_hash = null where id = $1").await;
    let t = c.tela().await;
    let (_, v) = c.de(&t, "POST", "/eu/prova/esperar", None).await;
    assert_eq!(codigo(&v), "nada_a_esperar");
    assert_eq!(c.troca_pin(&t).await.0, S::NO_CONTENT);
}

/// Com a prova pendente o prontuário espera, e a tela sabe o que é dela. O PIN de antes abre na hora, sem entrar de novo.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_prontuario_abre_na_hora_com_o_pin_de_antes(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let t = c.tela().await;
    let abre = async || c.de(&t, "GET", "/prontuario", None).await;
    assert_eq!(abre().await.0, S::OK);
    for meio in [json!({ "prova": true }), json!({ "conferir": true })] {
        let rota = format!("/equipe/{}/senha", c.medica);
        let pede = json!({ "pin": PIN, "senha": "lagoa clara 82", "motivo": "esqueceu a senha" });
        assert_eq!(c.b.pede(0, Cargo::Gerencia, "POST", &rota, Some(pede)).await.0, S::NO_CONTENT);
        c.roda("delete from senhas_provisorias where usuario_id = $1").await;
        let t = c.tela().await;
        let abre = async || c.de(&t, "GET", "/prontuario", None).await;
        let (s, v) = abre().await;
        assert_eq!((s, codigo(&v)), (S::FORBIDDEN, "prove_que_e_voce"));
        assert_eq!(c.de(&t, "GET", "/dia", None).await.0, S::OK, "a agenda segue");
        let eu = c.de(&t, "GET", "/eu", None).await.1;
        assert!(
            eu["permissoes"].as_array().unwrap().contains(&json!("VerProntuario")),
            "o menu continua o dela: {eu}"
        );
        let rota = if meio.get("prova").is_some() { "/eu/prova" } else { "/eu/conferir" };
        assert_eq!(c.de(&t, "POST", rota, Some(json!({ "pin": PIN }))).await.0, S::NO_CONTENT);
        assert_eq!(abre().await.0, S::OK, "{rota} abre no pedido seguinte");
    }
}

/// Trocar de conta se diz à parte, e só com a prova certa.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_vai_trocar_de_conta_diz_com_o_pin(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let t = c.tela().await;
    let marcada = async || -> bool {
        let q = sqlx::query_scalar(
            "select exists (select from sessoes where usuario_id = $1 and troca_em is not null)",
        );
        q.bind(c.medica).fetch_one(&c.b.dono).await.unwrap()
    };
    c.de(&t, "POST", "/eu/prova", Some(json!({ "pin": PIN }))).await;
    assert!(!marcada().await, "provar por outro motivo não solta a ficha");
    c.de(&t, "POST", "/eu/prova", Some(json!({ "pin": "0000", "troca": true }))).await;
    assert!(!marcada().await);
    assert_eq!(
        c.de(&t, "POST", "/eu/prova", Some(json!({ "pin": PIN, "troca": true }))).await.0,
        S::NO_CONTENT
    );
    assert!(marcada().await);
}

/// A recepção não assina: a senha nova que a gerência deu serve, sem nada a mais.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_nao_assina_nem_le_prontuario_nao_prova_nada(dono: PgPool) {
    let mut c = Cena::nova(dono).await;
    c.medica = c.b.casas[0].pessoas[&Cargo::Recepcao].id;
    c.roda("update usuarios set pin_hash = null where id = $1").await;
    let t = c.com_a_provisoria().await;
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["prova"], Value::Null);
    assert_eq!(c.troca_pin(&t).await.0, S::NO_CONTENT);
}

/// Com ou sem correio, quem teve a conta mexida lê isso ao entrar, com o nome de quem mexeu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_aviso_sai_dentro_do_sistema_sem_correio(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let t = c.com_a_provisoria().await;
    let (_, v) = c.de(&t, "GET", "/eu/avisos", None).await;
    let l = v["itens"].as_array().unwrap();
    assert_eq!(l.len(), 2, "a que a gerência deu e a que se escolheu: {v}");
    assert!(l.iter().any(|a| a["tipo"] == "senha_trocada" && a["por"] == "Gerencia"), "{v}");
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["avisos"], 2);
    // Só ela vê e só ela dá por visto.
    assert_eq!(c.b.pede(0, Cargo::Gerencia, "GET", "/eu/avisos", None).await.1["itens"], json!([]));
    assert_eq!(c.b.pede(1, Cargo::Profissional, "GET", "/eu/avisos", None).await.1["itens"], json!([]));
    assert_eq!(c.b.pede(0, Cargo::Gerencia, "POST", "/eu/avisos/vistos", None).await.0, S::NO_CONTENT);
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["avisos"], 2);
    assert_eq!(c.de(&t, "POST", "/eu/avisos/vistos", None).await.0, S::NO_CONTENT);
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["avisos"], 0);
}

/// Quem trocou a própria senha já sabe: em uma semana sem reclamar, o aviso sai do alto da tela e fica na lista.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_senha_que_a_pessoa_trocou_nao_avisa_para_sempre(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let t = c.com_a_provisoria().await;
    sqlx::query("update avisos_da_conta set em = now() - interval '8 days'")
        .execute(&c.b.dono)
        .await
        .unwrap();
    let (_, v) = c.de(&t, "GET", "/eu/avisos", None).await;
    let novos: Vec<&Value> = v["itens"].as_array().unwrap().iter().filter(|a| a["visto"] == false).collect();
    assert_eq!(novos.len(), 1, "a que a gerência deu espera ser lida: {v}");
    assert_eq!(novos[0]["por"], "Gerencia");
    assert_eq!(v["itens"].as_array().unwrap().len(), 2, "a outra continua na lista");
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["avisos"], 1);
}

/// Escolher a própria senha no primeiro acesso é o que o sistema pede: ninguém pergunta se foi ela mesma.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_acabou_de_entrar_nao_e_avisado_da_propria_senha(dono: PgPool) {
    let mut c = Cena::nova(dono).await;
    let id = Uuid::now_v7();
    let nova = json!({ "id": id, "nome": "Cleide Moraes", "email": "cleide@x.exemplo", "cargo": "Recepcao", "senha": "lagoa clara 82" });
    assert_eq!(c.b.pede(0, Cargo::Gerencia, "POST", "/equipe", Some(nova)).await.0, S::CREATED);
    c.medica = id;
    let t = c.tela().await;
    let troca = |de: &str, para: &str| Some(json!({ "atual": de, "nova": para }));
    assert_eq!(c.de(&t, "PUT", "/eu/senha", troca("lagoa clara 82", MINHA)).await.0, S::NO_CONTENT);
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["avisos"], 0);
    assert_eq!(c.de(&t, "GET", "/eu/avisos", None).await.1["itens"], json!([]));
    // Da segunda vez em diante o aviso volta.
    assert_eq!(c.de(&t, "PUT", "/eu/senha", troca(MINHA, "outra ponte de pedra")).await.0, S::NO_CONTENT);
    assert_eq!(c.de(&t, "GET", "/eu", None).await.1["avisos"], 1);
}
