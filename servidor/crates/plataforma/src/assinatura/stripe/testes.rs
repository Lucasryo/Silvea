#![allow(clippy::unwrap_used, clippy::panic)]
//! A conversa inteira com o Stripe de mentira, sem rede e sem banco. O que ele responde segue o formato publicado.
use nucleo::Config;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use time::{Duration as Tempo, Month};
use uuid::Uuid;

use super::{super::conta::Segredos, *};

#[path = "../../../tests/comum/stripe.rs"]
mod falso;
use falso::{CHAVE, SEGREDO, Stripe, assina};

const VALOR: i64 = 12_345;

struct Mesa {
    app: App,
    c: Conta,
    s: Stripe,
}

fn app() -> App {
    let url = "postgres://ninguem@127.0.0.1:1/nada";
    App::novo(Config::de_teste(url.into()), PgPoolOptions::new().connect_lazy(url).unwrap())
}

async fn mesa() -> Mesa {
    let s = Stripe::liga().await;
    let c = Conta {
        endereco: s.endereco.clone(),
        segredos: Segredos { chave: CHAVE.into(), aviso: SEGREDO.into() },
    };
    Mesa { app: app(), c, s }
}

fn cliente(nome: &str) -> NovoCliente {
    NovoCliente {
        clinica: Uuid::from_u128(7),
        nome: nome.into(),
        email: Some("contato@clinica.exemplo".into()),
        no_lugar: None,
    }
}

impl Mesa {
    async fn pedido(&self, dias_de_teste: Option<i64>) -> Pedido {
        Pedido {
            tentativa: nucleo::novo_id(),
            cliente: cria_cliente(&self.app, &self.c, &cliente("Clínica Lumiar")).await.unwrap(),
            plano: "Clínica".into(),
            valor: VALOR,
            comeca: dias_de_teste.map(|d| self.s.agora() + Tempo::days(d)),
            desconto: None,
            deu_certo: "http://lumiar.localhost:8081/meu-plano?pagou=sim".into(),
            desistiu: "http://lumiar.localhost:8081/meu-plano?pagou=nao".into(),
        }
    }
    async fn assina(&self, dias_de_teste: Option<i64>) -> String {
        let p = self.pedido(dias_de_teste).await;
        let fora = abre_pagina(&self.app, &self.c, &p).await.unwrap().fora;
        let a = self.s.paga(&fora);
        assert_eq!(pagina(&self.app, &self.c, &fora).await.unwrap(), ComoFicou::Assinou(a.clone()));
        a
    }
    async fn foto(&self, a: &str) -> Foto {
        assinatura(&self.app, &self.c, a).await.unwrap()
    }
    /// O dia de Brasília em que a assinatura vira.
    fn vira_em(&self, a: &str) -> Date {
        dia(&self.s.assinatura(a)["items"]["data"][0]["current_period_end"]).unwrap()
    }
}

#[tokio::test]
async fn a_pagina_diz_ate_quando_vai_o_desconto() {
    let m = mesa().await;
    for (desconto, diz) in [
        (None, json!(null)),
        (Some((1, 19_900)), json!("Este valor vale só na primeira cobrança. Depois, R$ 199 por mês.")),
        (
            Some((3, 123_450)),
            json!("Este valor vale nas 3 primeiras cobranças. Depois, R$ 1.234,50 por mês."),
        ),
    ] {
        let p = Pedido { desconto, ..m.pedido(None).await };
        let fora = abre_pagina(&m.app, &m.c, &p).await.unwrap().fora;
        assert_eq!(m.s.assinatura(&fora)["_diz"], diz);
    }
}

#[tokio::test]
async fn do_teste_ate_a_segunda_mensalidade() {
    let m = mesa().await;
    prova(&m.app, &m.c, None).await.unwrap();
    let a = m.assina(Some(10)).await;

    let comeca = m.vira_em(&a);
    let f = m.foto(&a).await;
    assert_eq!((f.situacao, f.valor, f.pago_ate, f.cobra_em), (Situacao::Marcada, VALOR, None, Some(comeca)));
    assert_eq!((f.como, f.final_do_cartao.as_deref()), (Some(Como::Cartao), Some("4242")));
    assert!(f.faturas.is_empty(), "a de valor zero do teste não é cobrança");

    // Na primeira hora depois do teste já é `active`, e nada entrou ainda.
    m.s.vira(&a);
    assert_eq!(m.s.assinatura(&a)["status"], "active");
    let f = m.foto(&a).await;
    assert_eq!((f.situacao, f.pago_ate, f.faturas.len()), (Situacao::Marcada, None, 0));

    m.s.cobra(&a);
    let f = m.foto(&a).await;
    let fim = m.vira_em(&a);
    assert_eq!((f.situacao, f.pago_ate, f.cobra_em), (Situacao::Ativa, Some(fim), Some(fim)));
    let [uma] = f.faturas.as_slice() else { panic!("{:?}", f.faturas) };
    assert_eq!((uma.valor, uma.situacao, uma.de, uma.ate), (VALOR, SituacaoDaFatura::Paga, comeca, fim));
    assert_eq!(uma.paga_em, Some(comeca));
    assert!(uma.ver.as_deref().unwrap().contains(&uma.fora));

    // O mês seguinte, também na hora do rascunho: quem já pagava não deixa de estar em dia.
    m.s.vira(&a);
    let f = m.foto(&a).await;
    assert_eq!((f.situacao, f.pago_ate), (Situacao::Ativa, Some(fim)));
    m.s.cobra(&a);
    let f = m.foto(&a).await;
    assert_eq!((f.pago_ate, f.faturas.len()), (Some(m.vira_em(&a)), 2));
    assert!(f.faturas[0].de > f.faturas[1].de, "a mais nova vem antes");
}

#[tokio::test]
async fn atrasa_paga_e_cancela() {
    let m = mesa().await;
    let a = m.assina(None).await;
    let pago = m.vira_em(&a);
    assert_eq!(m.foto(&a).await.situacao, Situacao::Ativa);

    m.s.falha_a_proxima(&a);
    m.s.avanca_mes(&a);
    let f = m.foto(&a).await;
    let de_novo = (m.s.agora() + Tempo::days(3)).to_offset(UtcOffset::from_hms(-3, 0, 0).unwrap()).date();
    assert_eq!((f.situacao, f.pago_ate, f.cobra_em), (Situacao::Atrasada, Some(pago), Some(de_novo)));
    assert_eq!(f.faturas[0].situacao, SituacaoDaFatura::Aberta);
    assert_eq!(f.faturas[0].paga_em, None);
    m.s.escreve(&a, "status", json!("unpaid"));
    assert_eq!(m.foto(&a).await.situacao, Situacao::Atrasada);

    m.s.paga_o_atraso(&a);
    let f = m.foto(&a).await;
    assert_eq!((f.situacao, f.pago_ate), (Situacao::Ativa, Some(m.vira_em(&a))));

    // Cancelou no portal: vale até o fim do que pagou, e ninguém promete outra cobrança.
    m.s.cancela_no_fim(&a);
    let f = m.foto(&a).await;
    assert_eq!((f.situacao, f.cancela_em, f.cobra_em), (Situacao::Ativa, Some(m.vira_em(&a)), None));

    cancela(&m.app, &m.c, &a).await.unwrap();
    cancela(&m.app, &m.c, &a).await.unwrap();
    let f = m.foto(&a).await;
    let hoje = m.s.agora().to_offset(UtcOffset::from_hms(-3, 0, 0).unwrap()).date();
    assert_eq!((f.situacao, f.cancela_em, f.cobra_em), (Situacao::Cancelada, Some(hoje), None));
    assert!(muda_valor(&m.app, &m.c, &a, 999).await.unwrap_err().de_vez);
    assert!(cancela(&m.app, &m.c, "sub_nenhuma").await.unwrap_err().de_vez);
}

#[tokio::test]
async fn boleto_emitido_nao_e_dinheiro() {
    let m = mesa().await;
    let p = m.pedido(None).await;
    let fora = abre_pagina(&m.app, &m.c, &p).await.unwrap().fora;
    let a = m.s.emite_boleto(&fora);
    assert_eq!(m.s.assinatura(&a)["status"], "active", "lá ela já nasce ativa");
    let f = m.foto(&a).await;
    assert_eq!((f.situacao, f.como, f.pago_ate), (Situacao::Espera, Some(Como::Boleto), None));

    m.s.paga_o_atraso(&a);
    let pago = m.vira_em(&a);
    assert_eq!(m.foto(&a).await.situacao, Situacao::Ativa);
    m.s.avanca_mes(&a);
    assert_eq!(m.s.assinatura(&a)["status"], "active");
    let f = m.foto(&a).await;
    assert_eq!((f.situacao, f.pago_ate), (Situacao::Atrasada, Some(pago)));
}

#[tokio::test]
async fn dinheiro_que_voltou_nao_conta() {
    let m = mesa().await;
    let a = m.assina(None).await;
    let antes = m.vira_em(&a);
    m.s.avanca_mes(&a);
    let agora = m.vira_em(&a);
    let nova = m.s.faturas(&a)[0].clone();

    for (como, situacao, conta) in [
        ("warning_needs_response", Situacao::Ativa, SituacaoDaFatura::Paga),
        ("needs_response", Situacao::Atrasada, SituacaoDaFatura::Contestada),
        ("lost", Situacao::Atrasada, SituacaoDaFatura::Contestada),
        ("won", Situacao::Ativa, SituacaoDaFatura::Paga),
    ] {
        m.s.contesta(&nova, como);
        let f = m.foto(&a).await;
        let ate = if conta == SituacaoDaFatura::Paga { agora } else { antes };
        assert_eq!((f.situacao, f.faturas[0].situacao, f.pago_ate), (situacao, conta, Some(ate)), "{como}");
    }
    // Devolver é escolha da Silvea: não deixa a clínica em atraso.
    m.s.devolve(&nova);
    let f = m.foto(&a).await;
    assert_eq!((f.situacao, f.pago_ate), (Situacao::Ativa, Some(antes)));
    assert_eq!(f.faturas[0].situacao, SituacaoDaFatura::Devolvida);
}

#[tokio::test]
async fn o_acerto_pago_nao_esconde_a_mensalidade_contestada() {
    let m = mesa().await;
    let a = m.assina(None).await;
    let mensalidade = m.s.faturas(&a)[0].clone();
    let la = agora(&m.app, &m.c, &a).await.unwrap();
    let t = Troca {
        id: Uuid::now_v7(),
        nome: "Silvea, plano Rede".into(),
        valor: la.valor * 3,
        cobra: Some(OffsetDateTime::now_utc()),
    };
    assert!(troca(&m.app, &m.c, &la, &t).await.is_ok());
    assert_eq!(m.s.faturas(&a).len(), 2);
    assert_eq!(m.foto(&a).await.situacao, Situacao::Ativa);
    m.s.contesta(&mensalidade, "needs_response");
    assert_eq!(m.foto(&a).await.situacao, Situacao::Atrasada);
}

#[tokio::test]
async fn as_situacoes_sem_botao() {
    let m = mesa().await;
    let (nova, antiga) = (m.assina(Some(10)).await, m.assina(None).await);
    for (de_la, sem_pagar, ja_pagou) in [
        ("incomplete", Situacao::Espera, Situacao::Espera),
        ("incomplete_expired", Situacao::Cancelada, Situacao::Cancelada),
        ("paused", Situacao::Espera, Situacao::Atrasada),
        ("past_due", Situacao::Atrasada, Situacao::Atrasada),
    ] {
        for (a, certa) in [(&nova, sem_pagar), (&antiga, ja_pagou)] {
            m.s.escreve(a, "status", json!(de_la));
            assert_eq!(m.foto(a).await.situacao, certa, "{de_la}");
        }
    }
    m.s.escreve(&nova, "status", json!("uma_nova"));
    let f = assinatura(&m.app, &m.c, &nova).await.unwrap_err();
    assert!(!f.de_vez, "{f:?}");
    // Tirou o cartão durante o teste.
    m.s.escreve(&nova, "status", json!("trialing"));
    m.s.escreve(&nova, "default_payment_method", Value::Null);
    assert_eq!(m.foto(&nova).await.situacao, Situacao::Espera);
}

#[tokio::test]
async fn o_mesmo_clique_nao_abre_duas_paginas() {
    let m = mesa().await;
    let p = m.pedido(Some(10)).await;
    let uma = abre_pagina(&m.app, &m.c, &p).await.unwrap();
    let outra = abre_pagina(&m.app, &m.c, &p).await.unwrap();
    assert_eq!((&uma.fora, &uma.ir), (&outra.fora, &outra.ir));
    assert_eq!(uma.expira_em, m.s.agora() + Tempo::days(1));
    let mudou = Pedido { valor: VALOR + 1, ..m.pedido(Some(10)).await };
    let f = abre_pagina(&m.app, &m.c, &Pedido { tentativa: p.tentativa, ..mudou }).await;
    assert!(f.err().unwrap().porque.contains("outros dados"));

    let chegou = m.s.chegou();
    let foi = chegou.iter().find(|c| c.caminho == "/v1/checkout/sessions").unwrap();
    let campo = |k| foi.campo(k).unwrap();
    assert_eq!(campo("allowed_payment_method_types[0]"), "card");
    assert_eq!(campo("locale"), "pt-BR");
    assert_eq!(campo("client_reference_id"), p.tentativa.to_string());
    assert_eq!(campo("line_items[0][price_data][product_data][name]"), "Silvea, plano Clínica");
    assert_eq!(campo("subscription_data[trial_end]"), p.comeca.unwrap().unix_timestamp().to_string());

    // Menos de 48 horas o Stripe não aceita, e preço zero nem sai daqui.
    assert!(abre_pagina(&m.app, &m.c, &m.pedido(Some(1)).await).await.err().unwrap().de_vez);
    let de_graca = Pedido { valor: 0, ..m.pedido(None).await };
    assert!(abre_pagina(&m.app, &m.c, &de_graca).await.err().unwrap().de_vez);

    // O mesmo cliente, até o nome mudar.
    let um = cria_cliente(&m.app, &m.c, &cliente("Clínica Lumiar")).await.unwrap();
    assert_eq!(um, p.cliente);
    assert_ne!(cria_cliente(&m.app, &m.c, &cliente("Lumiar")).await.unwrap(), um);
}

#[tokio::test]
async fn fechar_a_pagina_conta_como_ela_estava() {
    let m = mesa().await;
    let abre = async || {
        let p = m.pedido(None).await;
        abre_pagina(&m.app, &m.c, &p).await.unwrap().fora
    };
    let fora = abre().await;
    assert_eq!(pagina(&m.app, &m.c, &fora).await.unwrap(), ComoFicou::Aberta);
    for _ in 0..2 {
        assert_eq!(fecha_pagina(&m.app, &m.c, &fora).await.unwrap(), ComoFicou::Venceu);
    }
    let fora = abre().await;
    let a = m.s.paga(&fora);
    assert_eq!(fecha_pagina(&m.app, &m.c, &fora).await.unwrap(), ComoFicou::Assinou(a));
    assert!(pagina(&m.app, &m.c, "cs_nenhuma").await.unwrap_err().de_vez);
    // Número que não é número não vira endereço.
    let antes = m.s.chegou().len();
    assert!(pagina(&m.app, &m.c, "../customers").await.unwrap_err().de_vez);
    assert_eq!(m.s.chegou().len(), antes);
}

#[tokio::test]
async fn valor_novo_so_na_proxima_e_quantas_vezes_for() {
    let m = mesa().await;
    let a = m.assina(None).await;
    for v in [200, 300, 200, 300] {
        muda_valor(&m.app, &m.c, &a, v).await.unwrap();
        let f = m.foto(&a).await;
        assert_eq!((f.valor, f.faturas.len(), f.faturas[0].valor), (v, 1, VALOR));
    }
    let antes = m.s.chegou().len();
    muda_valor(&m.app, &m.c, &a, 300).await.unwrap();
    assert_eq!(m.s.chegou().len(), antes + 1, "já é este: só perguntou");
    m.s.avanca_mes(&a);
    assert_eq!(m.foto(&a).await.faturas[0].valor, 300);
}

#[tokio::test]
async fn o_que_da_errado_diz_se_adianta_tentar() {
    let m = mesa().await;
    let a = m.assina(None).await;

    // O erro deles fica guardado na chave: a segunda resolve, e repetir dá na mesma página.
    let p = m.pedido(None).await;
    m.s.tropeca(1);
    let uma = abre_pagina(&m.app, &m.c, &p).await.unwrap();
    assert_eq!(abre_pagina(&m.app, &m.c, &p).await.unwrap().fora, uma.fora);

    m.s.fora_do_ar(true);
    let f = assinatura(&m.app, &m.c, &a).await.unwrap_err();
    assert!(!f.de_vez, "{f:?}");
    m.s.fora_do_ar(false);

    m.s.sem_permissao(true);
    let f = prova(&m.app, &m.c, None).await.unwrap_err();
    assert!(f.de_vez && f.porque.starts_with("a chave não serve"), "{f:?}");
    m.s.sem_permissao(false);
    // As que faltam vêm todas de uma vez, pelo nome da tela de chaves.
    m.s.sem_permissao_em(&["products", "disputes", "billing_portal"]);
    let f = prova(&m.app, &m.c, None).await.unwrap_err();
    assert_eq!(f.porque, "a chave não serve: falta permissão nela em Products, Disputes, Customer portal");
    m.s.sem_permissao_em(&[]);

    let outra =
        Conta { segredos: Segredos { chave: "chave-errada".into(), aviso: String::new() }, ..m.c.clone() };
    let f = prova(&m.app, &outra, None).await.unwrap_err();
    assert_eq!((f.porque.as_str(), f.de_vez), ("a chave não serve", true));

    assert!(portal(&m.app, &m.c, &p.cliente, "http://x/meu-plano").await.unwrap().starts_with("https://"));
    m.s.sem_portal(true);
    assert_eq!(prova(&m.app, &m.c, None).await.unwrap_err().porque, SEM_PORTAL);
    assert_eq!(portal(&m.app, &m.c, &p.cliente, "http://x/").await.unwrap_err().porque, SEM_PORTAL);

    let ninguem = Conta { endereco: "http://127.0.0.1:1".into(), ..m.c.clone() };
    assert!(!prova(&m.app, &ninguem, None).await.unwrap_err().de_vez);
}

#[test]
fn pedir_para_esperar_nao_e_de_vez() {
    let nada = String::new;
    let de =
        |status| Falha::from(Nao::Recusou { status, tipo: nada(), codigo: nada(), campo: nada() }).de_vez;
    assert_eq!(
        [400, 401, 403, 404, 409, 429, 500, 503].map(de),
        [true, true, true, true, false, false, false, false]
    );
}

#[tokio::test]
async fn preco_novo_nao_cabe_no_produto_que_a_pagina_criou() {
    let m = mesa().await;
    let a = m.assina(None).await;
    let item = m.s.assinatura(&a)["items"]["data"][0].clone();
    let arquivado = item["price"]["product"].as_str().unwrap();
    // Sem código, o painel diz pelo menos o que o Stripe não aceitou.
    let campos = vec![
        ("items[0][id]", item["id"].as_str().unwrap().to_owned()),
        ("items[0][price_data][product]", arquivado.to_owned()),
        ("items[0][price_data][unit_amount]", "15000".into()),
    ];
    let n = pede(&m.app, &m.c, Method::POST, &format!("subscriptions/{a}"), campos, None).await.unwrap_err();
    assert_eq!(Falha::from(n).porque, "o Stripe recusou o pedido (400, items[0][price_data][product])");

    muda_valor(&m.app, &m.c, &a, 15_000).await.unwrap();
    let preco = m.s.assinatura(&a)["items"]["data"][0]["price"].clone();
    assert_eq!(preco["unit_amount"], 15_000);
    let agora_ = preco["product"].as_str().unwrap().to_owned();
    assert_ne!(agora_, arquivado);
    // O que já serve fica: outra mudança não cria mais um.
    muda_valor(&m.app, &m.c, &a, 16_000).await.unwrap();
    assert_eq!(m.s.assinatura(&a)["items"]["data"][0]["price"]["product"], agora_);
}

#[test]
fn o_dia_e_o_de_brasilia() {
    // 14/01/2027 às 2h30 em UTC ainda é dia 13 aqui.
    let t = OffsetDateTime::from_unix_timestamp(1_799_893_800).unwrap();
    assert_eq!((t.day(), t.hour()), (14, 2));
    assert_eq!(dia(&json!(1_799_893_800)), Date::from_calendar_date(2027, Month::January, 13).ok());
}

#[tokio::test]
async fn so_vale_o_aviso_assinado_e_novo() {
    let m = mesa().await;
    let a = m.assina(None).await;
    let quem = m.s.assinatura(&a)["customer"].as_str().unwrap().to_owned();
    let agora = OffsetDateTime::now_utc();
    let (corpo, cabeca) = m.s.aviso("customer.subscription.updated", &a);
    let v = confere_aviso(SEGREDO, &corpo, &cabeca, agora).unwrap();
    assert_eq!(
        (v.tipo.as_str(), v.cliente.as_deref()),
        ("customer.subscription.updated", Some(quem.as_str()))
    );
    let (do_cliente, c2) = m.s.aviso("customer.updated", &quem);
    assert_eq!(confere_aviso(SEGREDO, &do_cliente, &c2, agora).unwrap().cliente, Some(quem));

    let t = agora.unix_timestamp();
    let (certa, falsa) = (assina(SEGREDO, &corpo, t), assina("outro", &corpo, t));
    let vale = |c: &str| confere_aviso(SEGREDO, &corpo, c, agora).is_some();
    // Na troca do segredo vêm dois, e partes novas não atrapalham.
    assert!(vale(&format!("t={t},v1={falsa},v1={certa},v0={falsa},destination=we_x,payload=a25aefc6")));
    assert!(!vale(&format!("t={t},v1={falsa}")));
    assert!(!vale(&format!("t={t},v0={certa}")), "só o v1 prova");
    assert!(!vale(&format!("t={},v1={certa}", t + 1)));
    for torto in ["", "t=,v1=", "v1=x", "t=9999999999999999999,v1=00", &format!("v1={certa}")] {
        assert!(!vale(torto), "{torto}");
    }
    let mut outro = corpo.clone();
    outro.push(b' ');
    assert!(confere_aviso(SEGREDO, &outro, &cabeca, agora).is_none(), "o corpo mudou");
    let sem = format!("t={t},v1={}", assina("", &corpo, t));
    assert!(confere_aviso("", &corpo, &sem, agora).is_none(), "sem segredo ninguém entra");

    for (s, certo) in [(-299, true), (299, true), (-301, false), (301, false)] {
        let c = format!("t={},v1={}", t + s, assina(SEGREDO, &corpo, t + s));
        assert_eq!(vale(&c), certo, "{s} segundos");
    }
}

#[sqlx::test(migrator = "nucleo::banco::MIGRACOES")]
async fn a_conta_do_painel_fala_com_o_falso(dono: sqlx::PgPool) {
    let b = apoio::Banca::nova_com(dono, |_| axum::Router::new()).await;
    let casa = crate::Casa::nova(&b.app);
    assert!(super::super::conta(&casa).await.unwrap().is_none(), "desligada enquanto ninguém liga");
    let s = Stripe::liga().await;
    s.guarda(&b).await;
    let c = super::super::conta(&casa).await.unwrap().unwrap();
    prova(&b.app, &c, None).await.unwrap();
}

#[tokio::test]
async fn trocar_cobra_o_pedaco_que_falta_ou_nada_muda() {
    let m = mesa().await;
    let a = m.assina(None).await;
    m.s.faz_tempo(&a, 15);
    let la = agora(&m.app, &m.c, &a).await.unwrap();
    assert_eq!((la.valor, la.testa, la.para), (VALOR, false, false));
    let em = OffsetDateTime::now_utc();
    let falta = diferenca(&m.app, &m.c, &la, 3 * VALOR, em).await.unwrap();
    // A diferença de um mês inteiro, só pelo pedaço que falta dele. O mês tem de 28 a 31 dias.
    let item = m.s.assinatura(&a)["items"]["data"][0].clone();
    let dia = |c: &str| item[c].as_i64().unwrap();
    let (de, ate) = (dia("current_period_start"), dia("current_period_end"));
    let certo = 2 * VALOR * (ate - em.unix_timestamp()) / (ate - de);
    assert!((certo - 1..=certo + 1).contains(&falta), "{falta} em vez de {certo}");

    let t =
        Troca { id: nucleo::novo_id(), nome: "Silvea, plano Rede".into(), valor: 3 * VALOR, cobra: Some(em) };
    m.s.falha_a_proxima(&a);
    assert!(matches!(troca(&m.app, &m.c, &la, &t).await, Err(NaoTrocou::Cartao)));
    let f = m.foto(&a).await;
    assert_eq!((f.valor, f.mudanca, f.faturas.len()), (VALOR, None, 1));
    // O fornecedor guarda a recusa: a mesma troca volta recusada, com o cartão já bom. Quem tenta de novo faz outra.
    assert!(matches!(troca(&m.app, &m.c, &la, &t).await, Err(NaoTrocou::Cartao)));
    let t = Troca { id: nucleo::novo_id(), ..t };

    // Repetir a mesma troca não cobra outra vez.
    for _ in 0..2 {
        assert!(troca(&m.app, &m.c, &la, &t).await.is_ok());
    }
    let f = m.foto(&a).await;
    assert_eq!((f.valor, f.mudanca, f.situacao), (3 * VALOR, Some(t.id), Situacao::Ativa));
    let [acerto, mes] = f.faturas.as_slice() else { panic!("{:?}", f.faturas) };
    assert_eq!((acerto.valor, acerto.acerto, mes.acerto), (falta, true, false));
    assert_eq!((acerto.ate, f.pago_ate, f.vira_em), (mes.ate, Some(mes.ate), Some(mes.ate)));

    // Marcar para o mês que vem não cobra nada, e no mês seguinte sai o valor novo.
    let la = agora(&m.app, &m.c, &a).await.unwrap();
    let t = Troca { id: nucleo::novo_id(), nome: "Silvea, plano Essencial".into(), valor: 500, cobra: None };
    assert!(troca(&m.app, &m.c, &la, &t).await.is_ok());
    let f = m.foto(&a).await;
    assert_eq!((f.valor, f.mudanca, f.faturas.len()), (500, Some(t.id), 2));
    m.s.avanca_mes(&a);
    assert_eq!(m.foto(&a).await.faturas[0].valor, 500);

    // Não se sabe se valeu: quem chama espera a próxima pergunta. Terminada, nem tenta.
    let la = agora(&m.app, &m.c, &a).await.unwrap();
    m.s.fora_do_ar(true);
    let t = Troca { id: nucleo::novo_id(), ..t };
    assert!(
        matches!(troca(&m.app, &m.c, &la, &t).await, Err(NaoTrocou::Recusado(_))),
        "sem produto nada foi pedido"
    );
    m.s.fora_do_ar(false);
    m.s.engole_a_proxima();
    assert!(matches!(troca(&m.app, &m.c, &la, &t).await, Err(NaoTrocou::Talvez(_))));
    assert_eq!(m.foto(&a).await.mudanca, Some(t.id));
    m.s.cancela(&a);
    assert!(agora(&m.app, &m.c, &a).await.unwrap().para);
}
