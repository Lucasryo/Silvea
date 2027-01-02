//! O dinheiro da Silvea com a clínica: devolver sem cobrar de novo, encerrar sem receber, o preço que sobe com aviso, a
//! nota da mensalidade e o e-mail da compra.
#![allow(clippy::unwrap_used)]
mod comum;

use apoio::{Banca, codigo_de};
use axum::http::StatusCode as S;
use comum::{
    SENHA, banca,
    caixa::{self, Correio},
    codigo, contrata, liga,
    stripe::Stripe,
    versao_dos_termos,
};
use nucleo::Cargo::{Gerencia, Recepcao};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Duas clientes, planos com preço, cobrança ligada e o painel aberto.
struct Cena {
    b: Banca,
    s: Stripe,
    painel: String,
    segredo: Value,
}

async fn cena(dono: PgPool) -> Cena {
    let b = banca(dono).await;
    contrata(&b).await;
    roda(&b, "update planos set usuarios_ate = 200, preco = case id when 'essencial' then 10000 when 'clinica' then 20000 else 30000 end").await;
    let s = Stripe::liga().await;
    s.guarda(&b).await;
    let (painel, _, segredo) = liga(&b).await;
    Cena { b, s, painel, segredo }
}
async fn roda(b: &Banca, sql: &'static str) -> u64 {
    sqlx::query(sql).execute(&b.dono).await.unwrap().rows_affected()
}
async fn um<T>(b: &Banca, n: usize, sql: &'static str) -> T
where
    T: Send + Unpin + sqlx::Type<sqlx::Postgres> + for<'r> sqlx::Decode<'r, sqlx::Postgres>,
{
    sqlx::query_scalar(sql).bind(b.casas[n].id).fetch_one(&b.dono).await.unwrap()
}
/// Uma ação no histórico da clínica, com o detalhe da última.
async fn historico(b: &Banca, n: usize, acao: &str) -> Vec<Value> {
    sqlx::query_scalar("select detalhe from plataforma_historico where clinica_id = $1 and acao = $2 order by quando desc, id desc")
        .bind(b.casas[n].id)
        .bind(acao)
        .fetch_all(&b.dono)
        .await
        .unwrap()
}

impl Cena {
    async fn no_painel(&self, metodo: &str, rota: &str, c: Value) -> (S, Value) {
        let (st, _, v) = self.b.pede_cru("painel", Some(&self.painel), metodo, rota, Some(c)).await;
        (st, v)
    }
    async fn ve(&self, rota: &str) -> Value {
        let (st, _, v) = self.b.pede_cru("painel", Some(&self.painel), "GET", rota, None).await;
        assert_eq!(st, S::OK, "{v}");
        v
    }
    async fn item(&self, n: usize) -> Value {
        let id = json!(self.b.casas[n].id);
        let l = self.ve("/plataforma/assinaturas").await;
        l["itens"].as_array().unwrap().iter().find(|i| i["clinica"] == id).cloned().unwrap_or_default()
    }
    async fn mexe(&self, n: usize, mut c: Value) -> (S, Value) {
        c["versao"] = self.item(n).await["versao"].clone();
        self.no_painel("POST", &format!("/plataforma/clinicas/{}/assinatura", self.b.casas[n].id), c).await
    }
    async fn clinica(&self, n: usize) -> Value {
        let (st, v) = self.b.pede(n, Gerencia, "GET", "/assinatura", None).await;
        assert_eq!(st, S::OK, "{v}");
        v
    }
    async fn abre(&self, n: usize, plano: &str) -> String {
        let c = json!({ "plano": plano, "termos": versao_dos_termos() });
        let (st, v) = self.b.pede(n, Gerencia, "POST", "/assinatura/pagar", Some(c)).await;
        assert_eq!(st, S::OK, "{v}");
        v["ir"].as_str().unwrap().rsplit('/').next().unwrap().to_owned()
    }
    async fn confere(&self) {
        roda(&self.b, "update assinaturas set proxima_em = now()").await;
        plataforma::cobra_ja(&self.b.app).await.unwrap();
    }
    async fn assina(&self, n: usize, plano: &str) -> String {
        let a = self.s.paga(&self.abre(n, plano).await);
        self.confere().await;
        a
    }
    /// O código de agora, como se o de antes nunca tivesse sido usado.
    async fn codigo(&self) -> String {
        roda(&self.b, "update plataforma_fatores set ultimo_passo = 0, erros = 0, preso_ate = null").await;
        codigo_de(&self.segredo, 0)
    }
    /// Os incidentes abertos, pela regra.
    async fn alertas(&self) -> Vec<String> {
        plataforma::confere_ja(&self.b.app).await.unwrap();
        sqlx::query_scalar("select regra || ' ' || chave from plataforma_incidentes where fechou_em is null and regra in ('dinheiro_sem_par', 'porta_parada') order by 1")
            .fetch_all(&self.b.dono)
            .await
            .unwrap()
    }
    /// O que mudou nas assinaturas lá fora, na ordem.
    fn pedidos(&self) -> Vec<String> {
        let l = self.s.chegou();
        l.iter()
            .filter(|c| c.metodo == "DELETE" || c.caminho == "/v1/refunds")
            .map(|c| c.metodo.clone())
            .collect()
    }
}

/// Devolver a primeira mensalidade no painel do Stripe, sem cancelar, cobrava de novo no mês seguinte.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolvida_a_primeira_nada_mais_se_cobra(dono: PgPool) {
    let c = cena(dono).await;
    let a = c.assina(0, "clinica").await;
    c.s.devolve(&c.s.faturas(&a)[0]);
    c.confere().await;
    assert_eq!(c.s.assinatura(&a)["status"], "canceled");
    assert_eq!(c.item(0).await["situacao"], "cancelada");
    assert_eq!(historico(&c.b, 0, "parou_por_devolucao").await.len(), 1);
    assert!(c.alertas().await.is_empty(), "já parou: não há o que olhar");
    c.confere().await;
    assert_eq!(historico(&c.b, 0, "parou_por_devolucao").await.len(), 1, "uma vez só");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolver_um_mes_de_varios_chama_alguem(dono: PgPool) {
    let c = cena(dono).await;
    let a = c.assina(0, "clinica").await;
    c.s.avanca_mes(&a);
    c.confere().await;
    c.s.devolve(&c.s.faturas(&a)[0]);
    c.confere().await;
    assert_eq!(c.s.assinatura(&a)["status"], "active", "quem decide se para é uma pessoa");
    assert_eq!(c.item(0).await["olhar"], "devolvida");
    assert_eq!(c.alertas().await, [format!("dinheiro_sem_par {}/devolvida", c.b.casas[0].id)]);
    let (st, v) = c.mexe(0, json!({ "faz": "visto" })).await;
    assert_eq!((st, &v["olhar"]), (S::OK, &Value::Null), "{v}");
    c.confere().await;
    assert_eq!(c.item(0).await["olhar"], Value::Null, "o que alguém já viu não volta");
}

/// Um caminho só no painel: com código e motivo, para de cobrar antes e devolve depois.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolver_pelo_painel_para_antes_e_devolve_depois(dono: PgPool) {
    let c = cena(dono).await;
    let a = c.assina(0, "clinica").await;
    c.assina(1, "essencial").await;
    let i = c.item(0).await;
    let fatura = i["devolver"]["pagas"][0]["id"].clone();
    assert_eq!(
        (&i["devolver"]["pagas"][0]["valor"], &i["devolver"]["pagas"][0]["no_prazo"]),
        (&json!(20000), &json!(true)),
        "{i}"
    );
    let pede = |codigo: &str, motivo: &str, f: &Value| json!({ "faz": "devolve", "faturas": [f], "motivo": motivo, "codigo": codigo });
    let (st, v) = c.mexe(0, pede("000000", "Pediu no segundo dia", &fatura)).await;
    assert_eq!(st, S::UNPROCESSABLE_ENTITY, "{v}");
    let (st, _) = c.mexe(0, pede(&c.codigo().await, "", &fatura)).await;
    assert_eq!(st, S::UNPROCESSABLE_ENTITY, "sem motivo não vai");
    // A fatura da vizinha não se devolve por aqui.
    let (_, v) = c.mexe(1, pede(&c.codigo().await, "Pediu", &fatura)).await;
    assert_eq!(codigo(&v), "nada_a_devolver");
    assert!(c.pedidos().is_empty(), "nada saiu até aqui");

    let (st, v) = c.mexe(0, pede(&c.codigo().await, "Pediu no segundo dia", &fatura)).await;
    assert_eq!((st, &v["situacao"], &v["olhar"]), (S::OK, &json!("cancelada"), &Value::Null), "{v}");
    assert_eq!(v["devolver"]["pedidas"][0]["situacao"], "feita");
    assert_eq!(c.pedidos(), ["DELETE", "POST"]);
    assert_eq!(c.s.assinatura(&a)["status"], "canceled");
    assert_eq!(historico(&c.b, 0, "mexeu_assinatura").await[0]["motivo"], "Pediu no segundo dia");
    assert_eq!(c.clinica(0).await["faturas"][0]["situacao"], "devolvida");
    let (_, v) = c.mexe(0, pede(&c.codigo().await, "De novo", &fatura)).await;
    assert_eq!(codigo(&v), "nada_a_devolver", "duas vezes não devolve");
    assert_eq!(c.item(1).await["situacao"], "ativa", "a vizinha segue");
}

/// O fornecedor caiu depois do pedido: fica anotado, e a volta de sempre termina na mesma ordem.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolucao_que_caiu_no_meio_termina_sozinha(dono: PgPool) {
    let c = cena(dono).await;
    c.assina(0, "clinica").await;
    let fatura = c.item(0).await["devolver"]["pagas"][0]["id"].clone();
    c.s.fora_do_ar(true);
    let pedido =
        json!({ "faz": "devolve", "faturas": [fatura], "motivo": "Pediu", "codigo": c.codigo().await });
    let (st, v) = c.mexe(0, pedido).await;
    assert_eq!((st, &v["devolver"]["pedidas"][0]["situacao"]), (S::OK, &json!("pedida")), "{v}");
    c.s.fora_do_ar(false);
    c.confere().await;
    assert_eq!(c.item(0).await["devolver"]["pedidas"][0]["situacao"], "feita");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn encerrar_fecha_a_pagina_de_pagamento(dono: PgPool) {
    let c = cena(dono).await;
    let encerra = async |n: usize| {
        let id = c.b.casas[n].id;
        let versao: i32 = um(&c.b, n, "select versao from contratos where clinica_id = $1").await;
        let m = json!({ "versao": versao, "situacao": "encerrada", "aviso": "Pediu para sair." });
        c.no_painel("PATCH", &format!("/plataforma/clinicas/{id}"), m).await
    };
    let pagina = c.abre(0, "clinica").await;
    c.s.fora_do_ar(true);
    assert_eq!(codigo(&encerra(0).await.1), "pagina_aberta", "sem fechar a página, não encerra");
    c.s.fora_do_ar(false);
    assert_eq!(encerra(0).await.0, S::OK);
    assert_eq!(c.s.cliente(&pagina)["status"], "expired");
    // Pagou no mesmo instante: a clínica tem assinatura, e quem encerra fica sabendo.
    let outra = c.abre(1, "clinica").await;
    c.s.paga(&outra);
    assert_eq!(codigo(&encerra(1).await.1), "cobra_sozinho");
    assert_eq!(c.item(1).await["situacao"], "ativa");
}

/// Dinheiro que entra de clínica já encerrada: as próximas cobranças param, e alguém é chamado na hora.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn pagamento_de_encerrada_para_e_alerta(dono: PgPool) {
    let c = cena(dono).await;
    let pagina = c.abre(0, "clinica").await;
    sqlx::query("update contratos set situacao = 'encerrada', aviso = 'Saiu.' where clinica_id = $1")
        .bind(c.b.casas[0].id)
        .execute(&c.b.dono)
        .await
        .unwrap();
    let a = c.s.paga(&pagina);
    c.confere().await;
    assert_eq!(c.s.assinatura(&a)["status"], "canceled");
    assert_eq!(
        um::<String>(&c.b, 0, "select situacao from contratos where clinica_id = $1").await,
        "encerrada"
    );
    let i = c.item(0).await;
    assert_eq!(i["olhar"], "encerrada");
    assert_eq!(c.alertas().await, [format!("dinheiro_sem_par {}/encerrada", c.b.casas[0].id)]);
    // Devolvido, o alerta se fecha.
    let f = i["devolver"]["pagas"][0]["id"].clone();
    let p = json!({ "faz": "devolve", "faturas": [f], "motivo": "Pagou depois de sair", "codigo": c.codigo().await });
    let (st, v) = c.mexe(0, p).await;
    assert_eq!((st, &v["olhar"]), (S::OK, &Value::Null), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn provar_diz_o_que_corrigir_no_stripe(dono: PgPool) {
    let c = cena(dono).await;
    let prova = async || {
        let (st, v) = c.no_painel("POST", "/plataforma/provedores/cobranca/provar", json!({})).await;
        assert_eq!(st, S::OK, "{v}");
        v["erro"].as_str().unwrap_or_default().to_owned()
    };
    assert_eq!(prova().await, "");
    let url = c.ve("/plataforma/provedores/cobranca").await["avisos_em"].clone();
    c.s.portal_cancela(None);
    assert_eq!(prova().await, "o portal do cliente não deixa cancelar");
    c.s.portal_cancela(Some("immediately"));
    assert!(prova().await.contains("cancela na hora"));
    c.s.portal_cancela(Some("at_period_end"));
    c.s.avisa_em(&[
        json!({ "url": "https://outro.exemplo/aviso", "status": "enabled", "enabled_events": ["*"] }),
    ]);
    assert!(prova().await.contains("falta cadastrar o endereço"));
    c.s.avisa_em(&[json!({ "url": url, "status": "disabled", "enabled_events": ["*"] })]);
    assert!(prova().await.contains("desligado"));
    c.s.avisa_em(&[json!({ "url": url, "status": "enabled", "enabled_events": ["invoice.paid", "checkout.session.completed"] })]);
    let r = prova().await;
    assert!(r.contains("charge.refunded") && !r.contains("invoice.paid"), "{r}");
    c.s.sem_permissao_em(&["refunds", "webhook_endpoints"]);
    let r = prova().await;
    assert!(r.contains("Charges and Refunds") && r.contains("Webhook Endpoints"), "{r}");
}

/// Os termos prometem trinta dias de aviso. No cartão, o preço novo só entra na primeira cobrança depois deles.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn preco_de_quem_assina_sobe_com_trinta_dias(dono: PgPool) {
    let c = cena(dono).await;
    let a = c.assina(0, "essencial").await;
    let id = c.b.casas[0].id;
    let muda = async |valor: i64| {
        let versao: i32 = um(&c.b, 0, "select versao from contratos where clinica_id = $1").await;
        let r = c
            .no_painel(
                "PATCH",
                &format!("/plataforma/clinicas/{id}"),
                json!({ "versao": versao, "valor": valor }),
            )
            .await;
        assert_eq!(r.0, S::OK, "{}", r.1);
    };
    let la = || c.s.assinatura(&a)["items"]["data"][0]["price"]["unit_amount"].clone();
    muda(15000).await;
    let (st, v) = c.mexe(0, json!({ "faz": "valor" })).await;
    assert_eq!((st, &v["valor"], &v["aumento"]["para"]), (S::OK, &json!(10000), &json!(15000)), "{v}");
    assert_eq!(la(), 10000, "antes do prazo ninguém paga a mais");
    let aqui = c.clinica(0).await;
    assert_eq!((&aqui["aumento"]["de"], &aqui["aumento"]["para"]), (&json!(10000), &json!(15000)), "{aqui}");
    assert_eq!(codigo(&c.mexe(0, json!({ "faz": "valor" })).await.1), "ja_avisado");
    // A cobrança daqui a um mês cai antes ou depois dos trinta dias, conforme o mês. Aqui, é sempre antes.
    roda(&c.b, "update assinatura_aumentos set vale_em = vale_em + 20").await;
    c.confere().await;
    assert_eq!(la(), 10000);
    c.s.avanca_mes(&a);
    c.confere().await;
    assert_eq!(c.item(0).await["valor"], 15000);
    assert_eq!(la(), 15000, "a próxima já é depois do prazo");
    assert_eq!(historico(&c.b, 0, "preco_subiu").await.len(), 1);
    assert_eq!(c.clinica(0).await["aumento"], Value::Null);
    // Descer vale na hora.
    muda(12000).await;
    let (_, v) = c.mexe(0, json!({ "faz": "valor" })).await;
    assert_eq!((&v["valor"], la()), (&json!(12000), json!(12000)), "{v}");
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn preco_de_quem_paga_por_fora_sobe_no_dia(dono: PgPool) {
    let c = cena(dono).await;
    let id = c.b.casas[0].id;
    sqlx::query("insert into emails_confirmados (clinica_id, usuario_id, email) select clinica_id, id, email from usuarios where clinica_id = $1 and cargo = 'Gerencia'")
        .bind(id).execute(&c.b.dono).await.unwrap();
    let valor = async |n: usize| {
        um::<Option<i64>>(&c.b, n, "select valor from contratos where clinica_id = $1").await
    };
    // Um por um, na ficha da clínica.
    let m = json!({ "versao": 1, "valor": 18000 });
    let (st, v) = c.no_painel("PATCH", &format!("/plataforma/clinicas/{id}"), m).await;
    assert_eq!((st, &v["valor"]), (S::OK, &Value::Null), "{v}");
    assert_eq!(historico(&c.b, 0, "marcou_aumento").await[0]["para"], 18000);
    assert_eq!(historico(&c.b, 0, "marcou_aumento").await[0]["avisados"], 1);
    let carta: i64 =
        um(&c.b, 0, "select count(*) from correio_avisos where clinica_id = $1 and tipo = 'preco'").await;
    assert_eq!(carta, 1);
    // Ou para todas, mudando o plano.
    let p = c.ve("/plataforma/planos").await;
    let p = p["planos"]
        .as_array()
        .or(p["itens"].as_array())
        .or(p.as_array())
        .unwrap()
        .iter()
        .find(|p| p["id"] == "essencial")
        .unwrap()
        .clone();
    let novo = json!({ "nome": p["nome"], "preco": 14000, "usuarios_ate": p["usuarios_ate"], "fora": p["fora"],
        "versao": p["versao"], "quem_ja_esta": "muda" });
    let (st, v) = c.no_painel("PUT", "/plataforma/planos/essencial", novo).await;
    assert_eq!((st, &v["avisadas"]), (S::OK, &json!(2)), "{v}");
    assert_eq!((valor(0).await, valor(1).await), (Some(10000), Some(10000)), "as duas seguem no de antes");
    assert_eq!(c.clinica(1).await["aumento"]["para"], 14000);
    c.confere().await;
    assert_eq!(valor(1).await, Some(10000));
    roda(&c.b, "update assinatura_aumentos set vale_em = (now() at time zone 'America/Sao_Paulo')::date")
        .await;
    c.confere().await;
    assert_eq!((valor(0).await, valor(1).await), (None, None), "no dia, voltam a seguir o plano");
    assert_eq!(historico(&c.b, 1, "preco_subiu").await, [json!({ "de": 10000, "para": 14000 })]);
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_nota_se_pede_antes_e_se_escreve_no_painel(dono: PgPool) {
    let c = cena(dono).await;
    roda(&c.b, "delete from assinatura_notas").await;
    let paga = json!({ "plano": "clinica", "termos": versao_dos_termos() });
    let (_, v) = c.b.pede(0, Gerencia, "POST", "/assinatura/pagar", Some(paga)).await;
    assert_eq!(codigo(&v), "falta_nota");
    let de = |doc: &str| {
        json!({ "documento": doc, "nome": "Sofia Lins", "cep": "01310-100", "endereco": "Avenida Paulista", "numero": "1000",
        "complemento": "", "bairro": "Bela Vista", "cidade": "São Paulo", "uf": "sp" })
    };
    let guarda =
        async |n: usize, cargo, doc: &str| c.b.pede(n, cargo, "PUT", "/assinatura/nota", Some(de(doc))).await;
    assert_eq!(codigo(&guarda(0, Gerencia, "529.982.247-24").await.1), "documento_invalido");
    assert_eq!(guarda(0, Recepcao, "529.982.247-25").await.0, S::FORBIDDEN);
    let (st, v) = guarda(0, Gerencia, "529.982.247-25").await;
    assert_eq!(
        (st, &v["nota"]["documento"], &v["nota"]["uf"]),
        (S::OK, &json!("52998224725"), &json!("SP")),
        "{v}"
    );
    assert_eq!(c.clinica(1).await["nota"], Value::Null, "a vizinha não tem, e não vê");
    let guardado: String = um(
        &c.b,
        0,
        "select coalesce(string_agg(detalhe::text, ''), '') || '' from auditoria where clinica_id = $1",
    )
    .await;
    assert!(!guardado.contains("52998"), "o CPF não vai para o histórico");

    let a = c.assina(0, "clinica").await;
    assert!(
        c.s.chegou().iter().all(|p| p.campos.iter().all(|(_, v)| !v.contains("52998224725"))),
        "nem para quem cobra"
    );
    let l = c.ve("/plataforma/notas").await;
    let i = l["itens"][0].clone();
    assert_eq!(
        (&i["estado"], &i["valor"], &i["de"]["documento"]),
        (&json!("falta"), &json!(20000), &json!("52998224725")),
        "{l}"
    );
    let rota = format!("/plataforma/notas/{}/{}", c.b.casas[0].id, &l["mes"].as_str().unwrap()[..7]);
    let (st, v) = c.no_painel("PUT", &rota, json!({ "numero": "2027/15" })).await;
    assert_eq!(
        (st, &v["itens"][0]["estado"], &v["itens"][0]["numero"]),
        (S::OK, &json!("emitida"), &json!("2027/15")),
        "{v}"
    );
    let vizinha = rota.replace(&c.b.casas[0].id.to_string(), &c.b.casas[1].id.to_string());
    assert_eq!(codigo(&c.no_painel("PUT", &vizinha, json!({ "numero": "9" })).await.1), "nao_entrou");
    // Devolvido o dinheiro, a nota que saiu pede cancelamento.
    c.s.devolve(&c.s.faturas(&a)[0]);
    c.confere().await;
    assert_eq!(c.ve("/plataforma/notas").await["itens"][0]["estado"], "cancelar");
    let (_, v) = c.no_painel("PUT", &rota, json!({ "numero": "2027/15", "cancelada": true })).await;
    assert_eq!(v["itens"][0]["estado"], "cancelada", "{v}");
    roda(&c.b, "update plataforma_usuarios set papel = 'atendimento'").await;
    assert_eq!(
        c.b.pede_cru("painel", Some(&c.painel), "GET", "/plataforma/notas", None).await.0,
        S::FORBIDDEN
    );
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_email_da_compra_se_corrige_ate_confirmar(dono: PgPool) {
    let c = cena(dono).await;
    let hash = nucleo::senha::embaralha(SENHA.into()).await.unwrap();
    sqlx::query("update usuarios set senha_hash = $1 where cargo = 'Gerencia'")
        .bind(hash)
        .execute(&c.b.dono)
        .await
        .unwrap();
    let email = async || {
        um::<String>(&c.b, 0, "select email from usuarios where clinica_id = $1 and cargo = 'Gerencia'").await
    };
    let corrige = async |e: &str, senha: &str| {
        c.b.pede(0, Gerencia, "PUT", "/assinatura/email", Some(json!({ "email": e, "senha": senha }))).await
    };
    c.assina(0, "essencial").await;
    let era = email().await;
    assert_eq!(c.clinica(0).await["email"], json!({ "endereco": era, "confirmado": false, "corrige": true }));
    assert_eq!(codigo(&corrige("certo@lumiar.exemplo", "outra senha qualquer").await.1), "senha_errada");
    let (st, v) = corrige("Certo@lumiar.exemplo", SENHA).await;
    assert_eq!((st, &v["email"]["endereco"]), (S::OK, &json!("certo@lumiar.exemplo")), "{v}");
    let carta: i64 = um(&c.b, 0, "select count(*) from correio_avisos where clinica_id = $1 and tipo = 'email_corrigido' and email = 'certo@lumiar.exemplo'").await;
    assert_eq!(carta, 1, "a prova vai para o certo");
    c.confere().await;
    let cliente: String = um(&c.b, 0, "select cliente from assinaturas where clinica_id = $1").await;
    assert_eq!(c.s.cliente(&cliente)["email"], "certo@lumiar.exemplo", "o recibo também");
    // Provou: dali em diante, só pela Silvea.
    roda(&c.b, "insert into emails_confirmados (clinica_id, usuario_id, email) select clinica_id, id, email from usuarios where cargo = 'Gerencia'").await;
    assert_eq!(codigo(&corrige("outro@lumiar.exemplo", SENHA).await.1), "email_ja_confirmado");

    let rota = format!("/plataforma/clinicas/{}/email", c.b.casas[0].id);
    let troca = async |cod: String, motivo: &str| {
        c.no_painel("PUT", &rota, json!({ "email": "novo@lumiar.exemplo", "motivo": motivo, "codigo": cod }))
            .await
    };
    assert_eq!(troca("000000".into(), "Perdeu o e-mail").await.0, S::UNPROCESSABLE_ENTITY);
    assert_eq!(email().await, "certo@lumiar.exemplo");
    assert_eq!(troca(c.codigo().await, "").await.0, S::UNPROCESSABLE_ENTITY, "sem motivo não vai");
    let (st, v) = troca(c.codigo().await, "Perdeu o e-mail").await;
    assert_eq!(st, S::OK, "{v}");
    assert_eq!(email().await, "novo@lumiar.exemplo");
    assert_eq!(historico(&c.b, 0, "trocou_email_da_compra").await[0]["motivo"], "Perdeu o e-mail");
    let avisos: Vec<(String, String)> = sqlx::query_as(
        "select tipo, email from correio_avisos where clinica_id = $1 and situacao = 'espera' and tipo like 'email%' order by 1",
    )
    .bind(c.b.casas[0].id)
    .fetch_all(&c.b.dono)
    .await
    .unwrap();
    let par = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        avisos,
        [par("email_corrigido", "novo@lumiar.exemplo"), par("email_trocado", "certo@lumiar.exemplo")]
    );
    let (st, _) = c.b.pede(0, Gerencia, "GET", "/assinatura", None).await;
    assert_eq!(st, S::UNAUTHORIZED, "a sessão de antes caiu");
    let (st, _) = c.b.pede(1, Gerencia, "GET", "/assinatura", None).await;
    assert_eq!(st, S::OK, "a da vizinha não");
}

/// Trocar o e-mail é poder pedir senha nova: nem a Silvea alcança o de quem atende.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn so_o_email_de_quem_comprou_se_troca_por_fora(dono: PgPool) {
    let c = cena(dono).await;
    let clinica = c.b.casas[0].id;
    let mut con = c.b.dono.acquire().await.unwrap();
    let gente: Vec<(Uuid, String)> =
        sqlx::query_as("select id, cargo from usuarios where clinica_id = $1 and ativo order by cargo")
            .bind(clinica)
            .fetch_all(&mut *con)
            .await
            .unwrap();
    assert!(gente.iter().any(|(_, cargo)| cargo == "Profissional"), "{gente:?}");
    sqlx::raw_sql("set role silvea_plataforma").execute(&mut *con).await.unwrap();
    for (id, cargo) in &gente {
        for pela_silvea in [false, true] {
            let era: Option<String> = sqlx::query_scalar("select corrige_email($1, $2, $3, $4)")
                .bind(clinica)
                .bind(id)
                .bind(format!("{pela_silvea}@lumiar.exemplo"))
                .bind(pela_silvea)
                .fetch_one(&mut *con)
                .await
                .unwrap();
            assert_eq!(era.is_some(), cargo == "Gerencia", "{cargo}, pela Silvea: {pela_silvea}");
        }
    }
}

/// As cartas da cobrança na fila desta clínica, na ordem em que nasceram: o tipo e o valor.
async fn cartas(b: &Banca, n: usize) -> Vec<(String, Option<i64>)> {
    sqlx::query_as(
        "select tipo, (dados ->> 'valor')::bigint from correio_avisos where clinica_id = $1 and situacao <> 'desistiu' \
           and tipo in ('cobranca_recusada', 'vai_para_leitura', 'assinatura_acabou', 'devolvido', 'nao_devolvido') order by criado_em, id",
    )
    .bind(b.casas[n].id)
    .fetch_all(&b.dono)
    .await
    .unwrap()
}
fn carta(tipo: &str, valor: impl Into<Option<i64>>) -> (String, Option<i64>) {
    (tipo.into(), valor.into())
}

/// Voltou uma parte no painel do Stripe: a mensalidade continua paga, o painel chama alguém e as contas descem. Voltou o resto,
/// o que sai é só o resto.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolvida_em_parte_aparece_e_sai_das_contas(dono: PgPool) {
    let c = cena(dono).await;
    let a = c.assina(0, "clinica").await;
    c.assina(1, "essencial").await;
    let fatura = c.s.faturas(&a)[0].clone();
    let do_mes =
        "select sum(valor)::bigint from plataforma_faturas where clinica_id = $1 and situacao = 'paga'";
    assert_eq!(um::<Option<i64>>(&c.b, 0, do_mes).await, Some(20_000));
    c.s.devolve_parte(&fatura, 5_000);
    c.confere().await;
    c.confere().await;
    let i = c.item(0).await;
    assert_eq!((&i["situacao"], &i["olhar"]), (&json!("ativa"), &json!("parte")), "{i}");
    assert_eq!(
        (&i["devolver"]["pagas"][0]["valor"], &i["devolver"]["pagas"][0]["devolvido"]),
        (&json!(15_000), &json!(5_000)),
        "{i}"
    );
    assert_eq!(um::<Option<i64>>(&c.b, 0, do_mes).await, Some(15_000), "uma vez só");
    assert_eq!(c.alertas().await, [format!("dinheiro_sem_par {}/parte", c.b.casas[0].id)]);
    let f = c.clinica(0).await["faturas"][0].clone();
    assert_eq!(
        (&f["situacao"], &f["valor"], &f["devolvido"]),
        (&json!("paga"), &json!(20_000), &json!(5_000))
    );
    assert_eq!(cartas(&c.b, 0).await, [carta("devolvido", 5_000)]);
    let (st, v) = c.mexe(0, json!({ "faz": "visto" })).await;
    assert_eq!((st, &v["olhar"]), (S::OK, &Value::Null), "{v}");
    c.confere().await;
    assert_eq!(c.item(0).await["olhar"], Value::Null, "o que alguém já viu não volta");
    // Voltou mais um pouco: é outro fato.
    c.s.devolve_parte(&fatura, 1_000);
    c.confere().await;
    assert_eq!(c.item(0).await["olhar"], "parte");
    // O resto, pelo painel: o pedido é só do que falta.
    let pedido =
        json!({ "faz": "devolve", "faturas": [fatura], "motivo": "Foi embora", "codigo": c.codigo().await });
    let (st, v) = c.mexe(0, pedido).await;
    assert_eq!((st, &v["devolver"]["pedidas"][0]["valor"]), (S::OK, &json!(14_000)), "{v}");
    assert_eq!((&v["situacao"], &v["olhar"]), (&json!("cancelada"), &Value::Null), "{v}");
    assert_eq!(um::<Option<i64>>(&c.b, 0, do_mes).await, None);
    assert_eq!(
        cartas(&c.b, 0).await,
        [carta("devolvido", 5_000), carta("devolvido", 1_000), carta("devolvido", 14_000)],
        "terminou para devolver: uma carta só"
    );
    assert_eq!(c.item(1).await["olhar"], Value::Null, "a vizinha segue");
    assert!(cartas(&c.b, 1).await.is_empty());
}

/// Cartão recusado, marcada para leitura e assinatura que terminou chegam por e-mail a quem paga, uma vez cada.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_cobranca_avisa_quem_paga_uma_vez_por_fato(dono: PgPool) {
    let c = cena(dono).await;
    let correio = Correio::abre().await;
    caixa::liga(&c.b, &c.painel, correio.porta).await;
    let a = c.assina(0, "essencial").await;
    c.assina(1, "essencial").await;
    let chega = async |quantas: usize| -> Vec<String> {
        roda(&c.b, "update correio_avisos set proxima_em = now() where situacao = 'espera' and tipo not like 'chegada%'").await;
        while plataforma::manda_ja(&c.b.app).await.unwrap() > 0 {}
        let l: Vec<String> = correio.tira().iter().map(|m| caixa::lido(&m.1)).collect();
        assert_eq!(l.len(), quantas, "{l:#?}");
        l
    };
    roda(&c.b, "update correio_avisos set situacao = 'desistiu' where situacao = 'espera'").await;
    c.s.falha_a_proxima(&a);
    c.s.avanca_mes(&a);
    c.confere().await;
    c.confere().await;
    assert_eq!(cartas(&c.b, 0).await, [carta("cobranca_recusada", 10_000)]);
    let l = chega(1).await;
    assert!(
        l[0].contains("não passou") && l[0].contains("R$ 100,00") && l[0].contains("/meu-plano"),
        "{}",
        l[0]
    );

    // Marcar e desistir logo não conta a ninguém. Marcar de novo conta.
    roda(&c.b, "update assinaturas set atrasada_desde = atrasada_desde - 8 where situacao = 'atrasada'")
        .await;
    let marca = json!({ "faz": "leitura", "aviso": "A mensalidade está aberta." });
    assert_eq!(c.mexe(0, marca.clone()).await.0, S::OK);
    assert_eq!(c.mexe(0, json!({ "faz": "desiste" })).await.0, S::OK);
    chega(0).await;
    assert_eq!(c.mexe(0, marca).await.0, S::OK);
    let l = chega(1).await;
    assert!(l[0].contains("só para leitura") && l[0].contains("03:00"), "{}", l[0]);

    c.s.cancela(&a);
    c.confere().await;
    c.confere().await;
    let l = chega(1).await;
    assert!(l[0].contains("terminou") && l[0].contains("Nada mais é cobrado"), "{}", l[0]);
    assert!(cartas(&c.b, 1).await.is_empty(), "a vizinha não soube de nada");
}

/// O dinheiro não voltou: a carta não diz que volta, e a resposta do painel também não.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn devolucao_recusada_nao_diz_que_o_dinheiro_volta(dono: PgPool) {
    let c = cena(dono).await;
    c.assina(0, "clinica").await;
    let fatura = c.item(0).await["devolver"]["pagas"][0]["id"].clone();
    c.s.recusa_devolver(true);
    let pedido =
        json!({ "faz": "devolve", "faturas": [fatura], "motivo": "Pediu", "codigo": c.codigo().await });
    let (st, v) = c.mexe(0, pedido.clone()).await;
    assert_eq!((st, &v["devolver"]["pedidas"][0]["situacao"]), (S::OK, &json!("recusada")), "{v}");
    assert_eq!(cartas(&c.b, 0).await, [carta("nao_devolvido", 20_000)], "e nenhuma outra");
    c.s.recusa_devolver(false);
    let pedido =
        json!({ "faz": "devolve", "faturas": [fatura], "motivo": "De novo", "codigo": c.codigo().await });
    let (_, v) = c.mexe(0, pedido).await;
    assert_eq!(v["devolver"]["pedidas"][0]["situacao"], "feita", "{v}");
    assert_eq!(cartas(&c.b, 0).await, [carta("nao_devolvido", 20_000), carta("devolvido", 20_000)]);
}

/// Pediu o dinheiro de volta: o pedido toma o lugar do botão até ser resolvido ou o dinheiro voltar.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn quem_pediu_de_volta_acompanha_o_pedido(dono: PgPool) {
    let c = cena(dono).await;
    c.assina(0, "clinica").await;
    c.assina(1, "clinica").await;
    let pediu = async |n: usize| c.clinica(n).await["assinatura"]["pediu"].clone();
    let pede = async |mais: Value| {
        let mut corpo = json!({ "assunto": "Quero o dinheiro de volta", "texto": "Quero cancelar." });
        corpo.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        let (st, v) = c.b.pede(0, Gerencia, "POST", "/ajuda", Some(corpo)).await;
        assert_eq!(st, S::CREATED, "{v}");
        v
    };
    pede(json!({})).await;
    assert_eq!(pediu(0).await, Value::Null, "conversa comum não é pedido");
    let v = pede(json!({ "devolver": true })).await;
    let p = pediu(0).await;
    assert_eq!((&p["id"], &p["respondeu"]), (&v["id"], &json!(false)));
    assert!(p["em"].is_string() && p["ate"].is_string(), "{p}");
    assert_eq!(pediu(1).await, Value::Null, "a vizinha não pediu nada");
    roda(&c.b, "update ajuda_chamados set situacao = 'espera_clinica', prazo_em = null").await;
    assert_eq!(pediu(0).await["respondeu"], true);
    // Desistiu de pedir: ainda no prazo, o botão volta.
    let r = format!("/ajuda/{}/resolvido", v["id"].as_str().unwrap());
    assert!(c.b.pede(0, Gerencia, "POST", &r, Some(json!({}))).await.0.is_success());
    let a = c.clinica(0).await["assinatura"].clone();
    assert!(a["pediu"].is_null() && a["devolve_ate"].is_string(), "{a}");
    // O dinheiro voltou: o pedido já foi atendido, mesmo com a conversa aberta.
    pede(json!({ "devolver": true })).await;
    let fatura = c.item(0).await["devolver"]["pagas"][0]["id"].clone();
    let faz = json!({ "faz": "devolve", "faturas": [fatura], "motivo": "Pediu", "codigo": c.codigo().await });
    assert_eq!(c.mexe(0, faz).await.0, S::OK);
    assert_eq!(pediu(0).await, Value::Null);
}

/// Foi ao pagamento com um plano, voltou sem pagar: o que fica marcado é ele, e não o da abertura.
#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn o_plano_marcado_por_ultimo_fica(dono: PgPool) {
    let c = cena(dono).await;
    assert_eq!(c.clinica(0).await["marcado"], Value::Null);
    c.abre(0, "clinica").await;
    assert_eq!(c.clinica(0).await["marcado"], "clinica");
    let p = c.abre(0, "essencial").await;
    assert_eq!(c.clinica(0).await["marcado"], "essencial");
    assert_eq!(c.clinica(1).await["marcado"], Value::Null, "a vizinha não marcou nada");
    c.s.vence(&p);
    c.confere().await;
    assert_eq!(c.clinica(0).await["marcado"], "essencial", "a página venceu, e a escolha não");
    c.assina(0, "clinica").await;
    assert_eq!(c.clinica(0).await["marcado"], Value::Null, "pagou: vale o que ela assina");
}
