//! De quem é a ficha de quem atende: a que já escreveu não muda de conta, por nenhum caminho.

use apoio::Banca;
use axum::http::StatusCode as S;
use nucleo::{
    Cargo,
    desfazer::{Acao, Area, Peso},
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{E, G, P, codigo};

const FAZ: &[Acao] = &[
    Acao::nova("profissional", "mudou", "Ficha de quem atende", Peso::Leve, &[]),
    Acao::nova("profissional", "mudou_conta", "Conta de quem atende", Peso::Forte, &[]),
    Acao::nova("profissional", "desligou", "Quem atende saiu da agenda", Peso::Leve, &[]),
    Acao::nova("profissional", "religou", "Quem atende voltou para a agenda", Peso::Leve, &[]),
];

struct Cena {
    b: Banca,
    ficha: Uuid,
}

impl Cena {
    /// Quem atende tem registro na ficha. A enfermeira tem conta, e ficha não.
    async fn nova(dono: PgPool) -> Self {
        let b = Banca::com_motor(dono, cadastro::rotas(), Area::nova("teste", FAZ, &[], &[])).await;
        let c = Self { ficha: b.casas[0].profissional, b };
        sqlx::query("insert into profissionais_ficha (clinica_id, profissional_id, conselho, numero, uf) values ($1, $2, 'CRM', '123456', 'SP')")
            .bind(c.casa()).bind(c.ficha).execute(&c.b.dono).await.unwrap();
        c
    }
    fn casa(&self) -> Uuid {
        self.b.casas[0].id
    }
    fn de(&self, c: Cargo) -> Uuid {
        self.b.casas[0].pessoas[&c].id
    }
    async fn escreve(&self, ficha: Uuid) {
        sqlx::query(
            "insert into atendimentos (clinica_id, id, paciente_id, profissional_id) values ($1, $2, $3, $4)",
        )
        .bind(self.casa())
        .bind(Uuid::now_v7())
        .bind(self.b.casas[0].paciente)
        .bind(ficha)
        .execute(&self.b.dono)
        .await
        .unwrap();
    }
    async fn na_ficha(&self) -> Option<Uuid> {
        let q = sqlx::query_scalar("select usuario_id from profissionais where id = $1").bind(self.ficha);
        q.fetch_one(&self.b.dono).await.unwrap()
    }
    async fn conta(&self, u: Option<Uuid>, com_pin: bool) -> (S, String) {
        let mut c = json!({ "versao": self.versao().await, "usuario_id": u });
        if com_pin {
            c["pin"] = json!(apoio::PIN);
            c["motivo"] = json!("acerto da equipe");
        }
        let (s, v) = self.b.pede(0, G, "PATCH", &format!("/profissionais/{}", self.ficha), Some(c)).await;
        (s, codigo(&v).to_owned())
    }
    async fn versao(&self) -> i32 {
        let q = sqlx::query_scalar("select versao from profissionais where id = $1").bind(self.ficha);
        q.fetch_one(&self.b.dono).await.unwrap()
    }
    async fn avisos(&self, tipo: &str, de: Cargo) -> i64 {
        sqlx::query_scalar("select count(*) from avisos_da_conta where tipo = $1 and usuario_id = $2")
            .bind(tipo)
            .bind(self.de(de))
            .fetch_one(&self.b.dono)
            .await
            .unwrap()
    }
}

fn recusa() -> (S, String) {
    (S::CONFLICT, "ficha_tem_dona".into())
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ficha_que_ja_escreveu_nao_muda_de_conta(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.escreve(c.ficha).await;
    assert_eq!(c.conta(Some(c.de(E)), true).await, recusa());
    assert_eq!(c.conta(Some(c.de(G)), true).await, recusa(), "nem para quem pede");
    assert_eq!(c.na_ficha().await, Some(c.de(P)));

    // Tirar a conta antes dá no mesmo: a ficha continua sendo dela.
    assert_eq!(c.conta(None, false).await.0, S::OK);
    assert_eq!(c.avisos("sua_ficha", P).await, 1, "a dona sabe que saiu");
    assert_eq!(c.conta(Some(c.de(E)), true).await, recusa());
    let liga = async |ativo: bool| {
        let corpo = json!({ "versao": c.versao().await, "ativo": ativo });
        c.b.pede(0, G, "PATCH", &format!("/profissionais/{}", c.ficha), Some(corpo)).await.0
    };
    liga(false).await;
    assert_eq!(c.conta(Some(c.de(E)), true).await, recusa(), "desligada também não");
    liga(true).await;
    assert_eq!(c.na_ficha().await, None);

    // A volta é só da dona, pede PIN e motivo, e avisa de novo.
    assert_eq!(c.conta(Some(c.de(P)), false).await, (S::UNPROCESSABLE_ENTITY, "pede_pin".into()));
    assert_eq!(c.conta(Some(c.de(P)), true).await.0, S::OK);
    assert_eq!(c.avisos("sua_ficha", P).await, 2, "e que voltou");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_desfazer_segue_a_mesma_regra(dono: PgPool) {
    let c = Cena::nova(dono).await;
    // Ninguém escreveu ainda: um engano de cadastro se acerta, e se desfaz.
    assert_eq!(c.conta(Some(c.de(E)), true).await.0, S::OK);
    let passo = c.b.passo(0).await;
    c.escreve(c.ficha).await;
    let rota = format!("/passos/{passo}/desfazer");
    let (_, v) = c.b.pede(0, G, "GET", &rota, None).await;
    assert_eq!(v["pede"], json!({ "motivo": true, "pin": true }), "{v}");
    assert!(v["por_que_nao"].as_str().unwrap().contains("não muda de conta"), "{v}");
    let sim = json!({ "versao": v["versao"], "pin": apoio::PIN, "motivo": "foi engano" });
    assert_eq!(c.b.pede(0, G, "POST", &rota, Some(sim)).await.0, S::CONFLICT);
    assert_eq!(c.na_ficha().await, Some(c.de(E)), "quem escreveu continua na ficha");

    // Tirar a conta e desfazer é devolver à mesma pessoa: pode, e ela sabe das duas vezes.
    assert_eq!(c.conta(None, false).await.0, S::OK);
    let passo = c.b.passo(0).await;
    let antes = c.avisos("sua_ficha", E).await;
    assert_eq!(c.b.volta(0, G, passo, "desfazer").await.0, S::OK);
    assert_eq!(c.na_ficha().await, Some(c.de(E)));
    assert_eq!(c.avisos("sua_ficha", E).await, antes + 1);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn ligar_ficha_sem_conta_pede_pin_e_avisa_quem_atende(dono: PgPool) {
    let c = Cena::nova(dono).await;
    // Uma segunda pessoa na agenda, que nunca teve conta.
    let nova = Uuid::now_v7();
    sqlx::query("insert into profissionais (clinica_id, id, nome, curto, ordem) values ($1, $2, 'Lia Fontes', 'Lia', 9)")
        .bind(c.casa()).bind(nova).execute(&c.b.dono).await.unwrap();
    let rota = format!("/profissionais/{nova}");
    let corpo = json!({ "versao": 1, "usuario_id": c.de(E) });
    let (s, v) = c.b.pede(0, G, "PATCH", &rota, Some(corpo.clone())).await;
    assert_eq!((s, codigo(&v)), (S::UNPROCESSABLE_ENTITY, "pede_pin"), "mesmo sem registro: {v}");
    let mut com = corpo;
    com["pin"] = json!(apoio::PIN);
    com["motivo"] = json!("agora ela entra no sistema");
    assert_eq!(c.b.pede(0, G, "PATCH", &rota, Some(com)).await.0, S::OK);
    assert_eq!((c.avisos("ficha_mudou", P).await, c.avisos("ficha_mudou", E).await), (1, 1));
    let motivo: Option<String> = sqlx::query_scalar(
        "select detalhe ->> 'motivo' from auditoria where acao = 'mudou_conta' and alvo_id = $1",
    )
    .bind(nova)
    .fetch_one(&c.b.dono)
    .await
    .unwrap();
    assert_eq!(motivo.as_deref(), Some("agora ela entra no sistema"));
    // A conta da vizinha não entra aqui.
    let de_la = c.b.casas[1].pessoas[&P].id;
    let (s, _) =
        c.b.pede(
            0,
            G,
            "PATCH",
            &rota,
            Some(json!({ "versao": 2, "usuario_id": de_la, "pin": apoio::PIN, "motivo": "acerto" })),
        )
        .await;
    assert!(s.is_client_error());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_mesma_pessoa_troca_de_conta_com_a_prova_dela(dono: PgPool) {
    let c = Cena::nova(dono).await;
    c.escreve(c.ficha).await;
    let prova = async |quando: &'static str| {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "update sessoes set troca_em = now() - interval '{quando}' where usuario_id = $1"
        )))
        .bind(c.de(P))
        .execute(&c.b.dono)
        .await
        .unwrap();
    };
    prova("20 minutes").await;
    assert_eq!(c.conta(Some(c.de(E)), true).await, recusa(), "a prova vale quinze minutos");
    prova("1 minute").await;
    assert_eq!(c.conta(Some(c.de(E)), true).await.0, S::OK);
    assert_eq!(c.avisos("sua_ficha", P).await, 1);
    // Vale uma troca só, e a volta pede a prova da conta nova.
    assert_eq!(c.conta(Some(c.de(P)), true).await, recusa());
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_registro_e_de_uma_ficha_so(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let nova = async |numero: &str| {
        let corpo = json!({ "nome": "Paula Reis", "usuario_id": c.de(E), "conselho": "CRM", "numero": numero, "uf": "SP",
            "pin": apoio::PIN, "motivo": "passou a atender" });
        let (s, v) = c.b.pede(0, G, "POST", "/profissionais", Some(corpo)).await;
        (s, codigo(&v).to_owned(), v["id"].clone())
    };
    let repetido = (S::CONFLICT, "registro_repetido".to_owned(), Value::Null);
    assert_eq!(nova("123456").await, repetido);
    // O jeito de escrever não faz outro número.
    for n in ["123.456", "0123456"] {
        assert_eq!(nova(n).await, repetido, "{n}");
    }
    // O número acertado depois não solta o de antes, se a ficha já tinha escrito com ele.
    c.escreve(c.ficha).await;
    let muda = json!({ "versao": 1, "numero": "654321", "pin": apoio::PIN, "motivo": "número errado" });
    let rota = format!("/profissionais/{}/ficha", c.ficha);
    let (s, v) = c.b.pede(0, G, "PATCH", &rota, Some(muda)).await;
    assert_eq!(s, S::OK, "{v}");
    assert_eq!(nova("123456").await, repetido);
    assert_eq!(nova("654321").await, repetido);
    let (s, _, id) = nova("777777").await;
    assert_eq!(s, S::CREATED);
    // Nem acertando a ficha nova depois.
    let muda = json!({ "versao": 1, "numero": "123456", "pin": apoio::PIN, "motivo": "número errado" });
    let rota = format!("/profissionais/{}/ficha", id.as_str().unwrap());
    let (s, v) = c.b.pede(0, G, "PATCH", &rota, Some(muda)).await;
    assert_eq!((s, codigo(&v)), (S::CONFLICT, "registro_repetido"));
}

/// O registro do Rio tem traço, ponto e o 52 na frente. Fica como a pessoa escreveu, e nenhum jeito de escrever abre a segunda.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_registro_do_rio_fica_inteiro(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let nova = async |nome: &str, numero: &str| {
        let corpo = json!({ "nome": nome, "conselho": "CRM", "numero": numero, "uf": "RJ" });
        let (s, v) = c.b.pede(0, G, "POST", "/profissionais", Some(corpo)).await;
        (s, codigo(&v).to_owned(), v["conselho"].clone())
    };
    assert_eq!(
        nova("Dr. Rui Paz", "52-98765-4").await,
        (S::CREATED, String::new(), json!("CRM 52-98765-4 RJ"))
    );
    for n in ["52.98765-4", "52987654", "98765-4", "52-098765-4"] {
        assert_eq!(nova("Dr. Rui Paz", n).await.1, "registro_repetido", "{n}");
    }
    // Cortado ou com espaço, o servidor recusa: nunca guarda outro número.
    for n in ["52", "52 98765-4"] {
        let (s, v, _) = nova("Dra. Lia", n).await;
        assert_eq!((s, v.as_str()), (S::UNPROCESSABLE_ENTITY, "registro_invalido"), "{n}");
    }
    assert_eq!(nova("Dra. Lia", "52-0107732-5").await.0, S::CREATED);
}

/// Quem assina é quem está na ficha na hora de assinar, e não quem estava quando a tela abriu.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_assina_quem_esta_na_ficha_agora(dono: PgPool) {
    let c = Cena::nova(dono).await;
    let (receita, documento) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query(
        "insert into receitas (clinica_id, id, paciente_id, profissional_id) values ($1, $2, $3, $4)",
    )
    .bind(c.casa())
    .bind(receita)
    .bind(c.b.casas[0].paciente)
    .bind(c.ficha)
    .execute(&c.b.dono)
    .await
    .unwrap();
    sqlx::query("insert into documentos (clinica_id, id, paciente_id, profissional_id, tipo, assina, titulo, base, texto, criado_por) \
         values ($1, $2, $3, $4, 'atestado', 'profissional', 'Atestado', 'x', 'x', $5)")
        .bind(c.casa()).bind(documento).bind(c.b.casas[0].paciente).bind(c.ficha).bind(c.de(P)).execute(&c.b.dono).await.unwrap();
    let assina = async |quem: Uuid| -> Vec<bool> {
        let mut deu = vec![];
        for (sql, id) in [
            (
                "update receitas set situacao = 'assinada', assinada_em = now(), assinada_por = $2, resumo_hash = '\\x01' where id = $1",
                receita,
            ),
            (
                "update documentos set situacao = 'emitido', emitido_em = now(), emitido_por = $2, resumo_hash = '\\x01' where id = $1",
                documento,
            ),
        ] {
            let r = sqlx::query(sql).bind(id).bind(quem).execute(&c.b.dono).await;
            deu.push(match r {
                Ok(_) => true,
                Err(e) => {
                    let regra = e.as_database_error().and_then(|e| e.constraint()).map(str::to_owned);
                    assert_eq!(regra.as_deref(), Some("assina_quem_esta_na_ficha"), "{e}");
                    false
                }
            });
        }
        deu
    };
    assert_eq!(assina(c.de(E)).await, [false, false]);
    assert_eq!(assina(c.de(P)).await, [true, true]);
}
