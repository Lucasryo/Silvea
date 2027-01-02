//! O Stripe. Só fala e traduz: não lê nem escreve o banco. Cada campo foi conferido em docs.stripe.com em 30/12/2026, na
//! versão da API que vai em todo pedido.
//!
//! Só cartão. O boleto não guarda meio de pagamento sem cobrar, então não serve para quem ainda está em teste, e não se
//! cobra sozinho no mês seguinte (docs.stripe.com/payments/boleto). Se um dia uma assinatura vier com boleto, a tradução
//! daqui já não conta como paga a fatura que ainda está aberta.

use std::{collections::HashMap, time::Duration};

use hmac::{Hmac, KeyInit as _, Mac as _};
use nucleo::{
    App,
    saida::{self, Method, Pedido as Ida, Url, header},
};
use serde_json::Value;
use sha2::Sha256;
use time::{Date, OffsetDateTime, UtcOffset};

use super::{
    Conta,
    cupons::reais,
    fornecedor::{
        Agora, Aviso, Como, ComoFicou, Falha, Fatura, Foto, NAO_TEM, NaoTrocou, NovoCliente, Pagina, Pedido,
        Situacao, SituacaoDaFatura, Troca, Volta,
    },
};

/// Fixa: a conta pode mudar de versão no painel do Stripe sem mudar o que chega aqui.
const VERSAO: &str = "2026-12-16.endive";
const PRAZO: Duration = Duration::from_secs(15);
/// Uma lista de pagamentos cheia fica bem abaixo disto. O que passar chega cortado, e não vale.
const LE: usize = 4 * 1024 * 1024;
/// Quanto um aviso pode demorar entre ser assinado e chegar.
const TOLERANCIA_S: i64 = 5 * 60;

type Campos<'a> = Vec<(&'a str, String)>;

fn falha<T>(porque: impl Into<String>, de_vez: bool) -> Volta<T> {
    Err(Falha { porque: porque.into(), de_vez })
}

/// O que o Stripe recusou, ou o que nem chegou nele.
enum Nao {
    /// `campo` é o nome do que ele não aceitou. Muita recusa vem sem código, e aí é só isso que diz o que houve.
    Recusou {
        status: u16,
        tipo: String,
        codigo: String,
        campo: String,
    },
    Falhou(Falha),
}
impl From<Nao> for Falha {
    fn from(n: Nao) -> Self {
        let (status, tipo, codigo, campo) = match n {
            Nao::Falhou(f) => return f,
            Nao::Recusou { status, tipo, codigo, campo } => (status, tipo, codigo, campo),
        };
        // A mensagem deles fica de fora: em inglês, e às vezes com um pedaço da chave.
        let (porque, de_vez) = match status {
            401 => ("a chave não serve".into(), true),
            403 => ("a chave não serve: falta permissão nela".into(), true),
            404 => (NAO_TEM.into(), true),
            400 if codigo == "resource_missing" && campo == "customer" => (NAO_TEM.into(), true),
            408 | 409 | 425 | 429 => ("o Stripe pediu para tentar daqui a pouco".into(), false),
            500.. => ("o Stripe está com problema agora".into(), false),
            _ if tipo == "idempotency_error" => ("a mesma tentativa voltou com outros dados".into(), true),
            _ => {
                let mut o_que = status.to_string();
                for t in [codigo, campo].iter().filter(|t| !t.is_empty()) {
                    o_que.push_str(", ");
                    o_que.push_str(t);
                }
                (format!("o Stripe recusou o pedido ({o_que})"), true)
            }
        };
        Self { porque, de_vez }
    }
}

/// Uma ida. `chave` é o que faz o mesmo pedido, repetido, não valer duas vezes.
async fn pede(
    app: &App,
    c: &Conta,
    metodo: Method,
    caminho: &str,
    campos: Campos<'_>,
    chave: Option<&str>,
) -> Result<Value, Nao> {
    let montagem = |porque: &str| Nao::Falhou(Falha { porque: porque.into(), de_vez: true });
    let mut u: Url =
        format!("{}/v1/{caminho}", c.endereco).parse().map_err(|_| montagem("o endereço não serve"))?;
    if !campos.is_empty() {
        u.query_pairs_mut().extend_pairs(campos);
    }
    let mut h = header::HeaderMap::new();
    let mut quem = header::HeaderValue::from_str(&format!("Bearer {}", c.segredos.chave))
        .map_err(|_| montagem("a chave não serve"))?;
    quem.set_sensitive(true);
    h.insert(header::AUTHORIZATION, quem);
    h.insert("stripe-version", header::HeaderValue::from_static(VERSAO));
    let mut corpo = vec![];
    if metodo == Method::POST {
        // A mesma escrita serve para o endereço e para o corpo.
        corpo = u.query().unwrap_or_default().as_bytes().to_vec();
        u.set_query(None);
        h.insert(header::CONTENT_TYPE, header::HeaderValue::from_static("application/x-www-form-urlencoded"));
    }
    if let Some(k) = chave {
        let k = header::HeaderValue::from_str(k).map_err(|_| montagem("a tentativa não serve"))?;
        h.insert("idempotency-key", k);
    }
    let ida = Ida { metodo, cabecalhos: h, corpo, prazo: PRAZO, le: LE };
    let veio = saida::manda(app, u, ida).await.map_err(|f| {
        Nao::Falhou(match f {
            saida::Falha::Endereco(p) => Falha { porque: p.into(), de_vez: false },
            saida::Falha::Montagem => {
                Falha { porque: "não deu para falar com o Stripe".into(), de_vez: true }
            }
            saida::Falha::Demorou => Falha { porque: "o Stripe demorou a responder".into(), de_vez: false },
            saida::Falha::Caiu => Falha { porque: "a conversa com o Stripe caiu".into(), de_vez: false },
        })
    })?;
    let v: Option<Value> = serde_json::from_slice(&veio.corpo).ok();
    if !veio.certo() {
        let codigo = |k: &str| {
            let t = v.as_ref().and_then(|v| v["error"][k].as_str()).unwrap_or_default();
            let serve = t.len() <= 80 && t.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
            if serve { t.to_owned() } else { String::new() }
        };
        let campo = v.as_ref().and_then(|v| v["error"]["param"].as_str()).unwrap_or_default();
        let serve = campo.len() <= 80
            && campo.bytes().all(|b| b.is_ascii_lowercase() || b"_[]0123456789".contains(&b));
        let campo = if serve { campo.to_owned() } else { String::new() };
        return Err(Nao::Recusou {
            status: veio.status,
            tipo: codigo("type"),
            codigo: codigo("code"),
            campo,
        });
    }
    v.ok_or_else(|| {
        Nao::Falhou(Falha { porque: "a resposta do Stripe não deu para ler".into(), de_vez: false })
    })
}

async fn le(app: &App, c: &Conta, caminho: &str, campos: Campos<'_>) -> Result<Value, Nao> {
    pede(app, c, Method::GET, caminho, campos, None).await
}

/// Cria ou muda algo uma vez só. O Stripe guarda por um dia a primeira resposta de cada chave, mesmo quando ela foi um
/// erro dele: por isso, depois de um erro desses, vale uma segunda chave, que também é sempre a mesma.
async fn escreve(app: &App, c: &Conta, caminho: &str, campos: Campos<'_>, chave: &str) -> Volta<Value> {
    match pede(app, c, Method::POST, caminho, campos.clone(), Some(chave)).await {
        Err(Nao::Recusou { status: 500.., .. }) => {
            Ok(pede(app, c, Method::POST, caminho, campos, Some(&format!("{chave}-2"))).await?)
        }
        r => Ok(r?),
    }
}

/// O número entra no caminho do pedido: só letra, algarismo e traço baixo.
fn numero(t: &str) -> Volta<&str> {
    let serve = (3..=200).contains(&t.len())
        && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if serve { Ok(t) } else { falha("o número guardado não é do Stripe", true) }
}

/// Um campo que vem só com o número, ou inteiro quando se pede.
fn id(v: &Value) -> Option<&str> {
    v.as_str().or_else(|| v["id"].as_str()).filter(|t| (3..=200).contains(&t.len()))
}

fn texto(v: &Value) -> Volta<String> {
    v.as_str().map_or_else(|| falha("a resposta do Stripe veio sem um campo", false), |t| Ok(t.to_owned()))
}

fn hora(v: &Value) -> Option<OffsetDateTime> {
    OffsetDateTime::from_unix_timestamp(v.as_i64()?).ok()
}

/// O dia em Brasília, que não muda de hora desde 2019.
fn dia(v: &Value) -> Option<Date> {
    Some(hora(v)?.to_offset(UtcOffset::from_hms(-3, 0, 0).ok()?).date())
}

fn itens(v: &Value) -> &[Value] {
    v["data"].as_array().map_or(&[], Vec::as_slice)
}

/// O que a cobrança usa, com o nome que a permissão tem na tela de chaves do Stripe.
const PERMISSOES: [(&str, &str); 9] = [
    ("customers", "Customers"),
    ("checkout/sessions", "Checkout Sessions"),
    ("subscriptions", "Subscriptions"),
    ("products", "Products"),
    ("invoices", "Invoices"),
    ("payment_intents", "PaymentIntents"),
    ("disputes", "Disputes"),
    ("refunds", "Charges and Refunds"),
    ("webhook_endpoints", "Webhook Endpoints"),
];

/// O que o endereço dos avisos precisa contar. Sem um deles a Silvea ainda descobre, só que mais tarde.
const AVISOS: [&str; 7] = [
    "checkout.session.completed",
    "customer.subscription.created",
    "customer.subscription.updated",
    "customer.subscription.deleted",
    "invoice.paid",
    "invoice.payment_failed",
    "charge.refunded",
];

/// A chave serve? Lê um de cada coisa que a cobrança usa, para a falta de permissão aparecer agora, e confere a página do
/// cliente e o aviso para `avisos_em`, quando vem. Não muda nada lá. Diz de uma vez todas as permissões que faltam: descobrir
/// uma por vez é voltar ao Stripe uma vez para cada.
pub async fn prova(app: &App, c: &Conta, avisos_em: Option<&str>) -> Volta<()> {
    let mut faltam = vec![];
    let mut ve = |r: Result<Value, Nao>, nome: &'static str| match r {
        Ok(v) => Ok(v),
        Err(Nao::Recusou { status: 403, .. }) => {
            faltam.push(nome);
            Ok(Value::Null)
        }
        Err(n) => Err(Falha::from(n)),
    };
    for (o_que, nome) in PERMISSOES {
        ve(le(app, c, o_que, vec![("limit", "1".into())]).await, nome)?;
    }
    let campos = vec![("is_default", "true".into()), ("active", "true".into()), ("limit", "1".into())];
    let portal = ve(le(app, c, "billing_portal/configurations", campos).await, "Customer portal")?;
    if !faltam.is_empty() {
        return falha(format!("a chave não serve: falta permissão nela em {}", faltam.join(", ")), true);
    }
    let Some(portal) = itens(&portal).first() else { return falha(SEM_PORTAL, true) };
    let cancelar = &portal["features"]["subscription_cancel"];
    if cancelar["enabled"] != true {
        return falha("o portal do cliente não deixa cancelar", true);
    }
    if cancelar["mode"] != "at_period_end" {
        return falha("o portal do cliente cancela na hora, e não no fim do período pago", true);
    }
    let Some(avisos_em) = avisos_em else { return Ok(()) };
    let l = le(app, c, "webhook_endpoints", vec![("limit", "100".into())]).await?;
    let nosso = |w: &&Value| w["url"].as_str().is_some_and(|u| u.trim_end_matches('/') == avisos_em);
    let nossos: Vec<&Value> = itens(&l).iter().filter(nosso).collect();
    let Some(aviso) = nossos.iter().find(|w| w["status"] == "enabled") else {
        let porque = if nossos.is_empty() {
            "falta cadastrar o endereço dos avisos no painel do Stripe"
        } else {
            "o endereço dos avisos está desligado no painel do Stripe"
        };
        return falha(porque, true);
    };
    let conta =
        |e: &str| aviso["enabled_events"].as_array().is_some_and(|l| l.iter().any(|x| x == "*" || x == e));
    let faltam: Vec<&str> = AVISOS.into_iter().filter(|e| !conta(e)).collect();
    if !faltam.is_empty() {
        return falha(format!("falta marcar no endereço dos avisos: {}", faltam.join(", ")), true);
    }
    Ok(())
}
const SEM_PORTAL: &str = "falta salvar o portal do cliente no painel do Stripe";

/// Repetir com a mesma clínica e os mesmos dados devolve o mesmo cliente. Se os dados mudaram no meio, nasce outro, e o que
/// ficou para trás não tem página nem assinatura.
pub async fn cria_cliente(app: &App, c: &Conta, n: &NovoCliente) -> Volta<String> {
    use sha2::Digest as _;
    let mut campos = vec![("name", n.nome.clone()), ("metadata[clinica]", n.clinica.to_string())];
    if let Some(e) = &n.email {
        campos.push(("email", e.clone()));
    }
    let dados = Sha256::digest(format!("{}\n{}", n.nome, n.email.as_deref().unwrap_or_default()));
    let resumo: String = dados.iter().take(8).map(|b| format!("{b:02x}")).collect();
    let mut chave = format!("cliente-{}-{resumo}", n.clinica);
    // Com a mesma chave, voltaria o que não existe mais.
    if let Some(velho) = &n.no_lugar {
        chave.push('-');
        chave.push_str(velho);
    }
    let v = escreve(app, c, "customers", campos, &chave).await?;
    texto(&v["id"])
}

/// O e-mail de quem paga mudou aqui: os recibos passam a ir para o certo.
pub async fn muda_email(app: &App, c: &Conta, cliente: &str, email: &str) -> Volta<()> {
    let caminho = format!("customers/{}", numero(cliente)?);
    pede(app, c, Method::POST, &caminho, vec![("email", email.to_owned())], None).await?;
    Ok(())
}

pub async fn abre_pagina(app: &App, c: &Conta, p: &Pedido) -> Volta<Pagina> {
    if p.valor <= 0 {
        // Valor zero abriria uma assinatura de graça.
        return falha("o plano está sem preço", true);
    }
    // `expires_at` fica de fora: sem ele a página vale um dia, e o pedido repetido precisa ser igual ao primeiro.
    let mut campos = vec![
        ("mode", "subscription".into()),
        ("customer", p.cliente.clone()),
        ("client_reference_id", p.tentativa.to_string()),
        ("locale", "pt-BR".into()),
        ("allowed_payment_method_types[0]", "card".into()),
        ("line_items[0][quantity]", "1".into()),
        ("line_items[0][price_data][currency]", "brl".into()),
        ("line_items[0][price_data][unit_amount]", p.valor.to_string()),
        ("line_items[0][price_data][recurring][interval]", "month".into()),
        ("line_items[0][price_data][product_data][name]", format!("Silvea, plano {}", p.plano)),
        ("success_url", p.deu_certo.clone()),
        ("cancel_url", p.desistiu.clone()),
    ];
    if let Some(t) = p.comeca {
        campos.push(("subscription_data[trial_end]", t.unix_timestamp().to_string()));
    }
    if let Some((vezes, depois)) = p.desconto {
        // O preço da página é o com desconto, e ela diz só "por mês": o que muda depois vai dito acima do botão.
        let quantas = if vezes == 1 {
            "Este valor vale só na primeira cobrança.".to_owned()
        } else {
            format!("Este valor vale nas {vezes} primeiras cobranças.")
        };
        campos
            .push(("custom_text[submit][message]", format!("{quantas} Depois, {} por mês.", reais(depois))));
    }
    let v = escreve(app, c, "checkout/sessions", campos, &format!("pagina-{}", p.tentativa)).await?;
    let expira_em = hora(&v["expires_at"]);
    let Some(expira_em) = expira_em else { return falha("a página de pagamento veio sem prazo", false) };
    Ok(Pagina { fora: texto(&v["id"])?, ir: texto(&v["url"])?, expira_em })
}

fn como_ficou(v: &Value) -> Volta<ComoFicou> {
    match (v["status"].as_str(), id(&v["subscription"])) {
        (Some("open"), _) => Ok(ComoFicou::Aberta),
        (Some("complete"), Some(s)) => Ok(ComoFicou::Assinou(s.to_owned())),
        (Some("expired"), _) => Ok(ComoFicou::Venceu),
        _ => falha("a página de pagamento está numa situação que a Silvea não conhece", false),
    }
}

pub async fn pagina(app: &App, c: &Conta, fora: &str) -> Volta<ComoFicou> {
    como_ficou(&le(app, c, &format!("checkout/sessions/{}", numero(fora)?), vec![]).await?)
}

/// Fecha a página para ninguém mais pagar por ela. Já paga ou já vencida não é falha: devolve como ficou.
pub async fn fecha_pagina(app: &App, c: &Conta, fora: &str) -> Volta<ComoFicou> {
    let caminho = format!("checkout/sessions/{}/expire", numero(fora)?);
    match pede(app, c, Method::POST, &caminho, vec![], None).await {
        Ok(v) => como_ficou(&v),
        // Só fecha a que está aberta. As outras respondem com recusa, e aí a pergunta diz qual das duas é.
        Err(Nao::Recusou { status: 400, .. }) => match pagina(app, c, fora).await? {
            ComoFicou::Aberta => falha("a página de pagamento ainda não fechou", false),
            f => Ok(f),
        },
        Err(n) => Err(n.into()),
    }
}

pub async fn assinatura(app: &App, c: &Conta, fora: &str) -> Volta<Foto> {
    let fora = numero(fora)?;
    let caminho = format!("subscriptions/{fora}");
    let (s, f) = tokio::try_join!(
        le(
            app,
            c,
            &caminho,
            vec![
                ("expand[0]", "default_payment_method".into()),
                ("expand[1]", "customer.invoice_settings.default_payment_method".into()),
            ],
        ),
        // Vêm da mais nova para a mais velha.
        le(
            app,
            c,
            "invoices",
            vec![
                ("subscription", fora.to_owned()),
                ("limit", "24".into()),
                ("expand[0]", "data.payments".into())
            ],
        ),
    )?;
    let mut mexidos = HashMap::new();
    if itens(&f).iter().any(|f| f["status"] == "paid" && f["total"].as_i64() > Some(0)) {
        let Some(cliente) = id(&s["customer"]) else { return falha("a assinatura veio sem cliente", false) };
        mexidos = devolvidos(app, c, cliente).await?;
    }
    traduz(&s, itens(&f), &mexidos)
}

/// Por pagamento: em que ficou, e quanto voltou.
type Mexidos = HashMap<String, (SituacaoDaFatura, i64)>;

/// Os pagamentos deste cliente que entraram e saíram de novo, inteiros ou em parte. A fatura continua `paid` lá: quem conta é a cobrança.
async fn devolvidos(app: &App, c: &Conta, cliente: &str) -> Volta<Mexidos> {
    let campos = vec![
        ("customer", cliente.to_owned()),
        ("limit", "100".into()),
        ("expand[0]", "data.latest_charge".into()),
    ];
    let l = le(app, c, "payment_intents", campos).await?;
    let mut mexidos = HashMap::new();
    for p in itens(&l) {
        let (Some(pi), cobranca) = (id(p), &p["latest_charge"]) else { continue };
        let voltou = cobranca["amount_refunded"].as_i64().unwrap_or(0).max(0);
        // Devolvida em parte ainda é paga, e diz quanto voltou.
        if cobranca["refunded"] != true && voltou > 0 {
            mexidos.insert(pi.to_owned(), (SituacaoDaFatura::Paga, voltou));
        }
        if cobranca["refunded"] == true {
            mexidos.insert(pi.to_owned(), (SituacaoDaFatura::Devolvida, voltou));
        } else if cobranca["disputed"] == true {
            let campos = vec![("payment_intent", pi.to_owned()), ("limit", "10".into())];
            let d = le(app, c, "disputes", campos).await?;
            // Enquanto se discute, o dinheiro sai da conta. Pergunta do banco (`warning_`) não tira nada, e ganha volta.
            let saiu = |d: &Value| {
                let s = d["status"].as_str().unwrap_or_default();
                !(s.starts_with("warning_") || s == "won" || s == "prevented")
            };
            if itens(&d).iter().any(saiu) {
                mexidos.insert(pi.to_owned(), (SituacaoDaFatura::Contestada, voltou));
            }
        }
    }
    Ok(mexidos)
}

/// A linha é a diferença de uma troca no meio do mês? O número mora num lugar ou no outro, conforme de onde a linha veio.
fn proporcional(l: &Value) -> bool {
    ["subscription_item_details", "invoice_item_details"].iter().any(|d| l["parent"][d]["proration"] == true)
}

/// O período que a fatura cobre, e se ela é só o acerto de uma troca. O período está na linha da mensalidade: o da fatura
/// inteira, na primeira, é só o instante dela.
fn periodo(f: &Value) -> Option<(Date, Date, bool)> {
    let linhas = itens(&f["lines"]);
    let acerto = !linhas.is_empty() && linhas.iter().all(proporcional);
    let da_linha = |l: &Value| {
        let (de, ate) = (l["period"]["start"].as_i64()?, l["period"]["end"].as_i64()?);
        (proporcional(l) == acerto && ate > de).then_some((ate, de))
    };
    let (ate, de) = linhas
        .iter()
        .filter_map(da_linha)
        .max()
        .or_else(|| Some((f["period_end"].as_i64()?, f["period_start"].as_i64()?)))?;
    Some((dia(&de.into())?, dia(&ate.into())?, acerto))
}

/// O que se sabe dos pagamentos desta fatura que mexeram depois de entrar.
fn mexeu<'a>(f: &'a Value, mexidos: &'a Mexidos) -> impl Iterator<Item = (SituacaoDaFatura, i64)> + use<'a> {
    let pagos = itens(&f["payments"]).iter().filter(|p| p["status"] == "paid");
    pagos.filter_map(|p| mexidos.get(id(&p["payment"]["payment_intent"])?).copied())
}

fn da_fatura(f: &Value, mexidos: &Mexidos) -> SituacaoDaFatura {
    match f["status"].as_str() {
        Some("paid") => {
            let achou = mexeu(f, mexidos).map(|m| m.0).find(|s| *s != SituacaoDaFatura::Paga);
            achou.unwrap_or(SituacaoDaFatura::Paga)
        }
        Some("open") => SituacaoDaFatura::Aberta,
        // `void` e `uncollectible`: ninguém vai cobrar mais.
        _ => SituacaoDaFatura::Perdida,
    }
}

/// O que veio de lá, nas palavras daqui. `faturas` vem da mais nova para a mais velha.
fn traduz(s: &Value, faturas: &[Value], mexidos: &Mexidos) -> Volta<Foto> {
    use SituacaoDaFatura::{Aberta, Contestada, Devolvida, Paga};
    let (Some(fora), Some(cliente)) = (id(s), id(&s["customer"])) else {
        return falha("a assinatura veio sem número", false);
    };
    let item = &s["items"]["data"][0];
    let Some(preco) = item["price"]["unit_amount"].as_i64() else {
        return falha("a assinatura veio sem preço", false);
    };
    // A de valor zero é a do teste, e o rascunho ainda vai virar cobrança: nenhuma das duas diz se pagou.
    let valem: Vec<&Value> =
        faturas.iter().filter(|f| f["status"] != "draft" && f["total"].as_i64() > Some(0)).collect();
    // A anulada nunca foi devida, e a que ninguém tentou receber ainda não está atrasada.
    let devida =
        valem.iter().find(|f| f["status"] != "void" && (f["status"] != "open" || f["attempted"] != false));
    // O acerto de uma troca, pago depois, não esconde a mensalidade contestada.
    let acerto = |f: &Value| periodo(f).is_some_and(|p| p.2);
    let contestou = valem
        .iter()
        .filter(|f| f["status"] == "paid")
        .scan(false, |chegou, f| (!std::mem::replace(chegou, *chegou || !acerto(f))).then_some(f))
        .any(|f| da_fatura(f, mexidos) == Contestada);
    let entrou = |f: &Value| matches!(da_fatura(f, mexidos), Paga | Devolvida);
    let ja_entrou = valem.iter().any(|f| f["status"] == "paid");

    let de_que = [&s["default_payment_method"], &s["customer"]["invoice_settings"]["default_payment_method"]]
        .into_iter()
        .find(|m| m.is_object());
    let tem_meio =
        de_que.is_some() || !s["default_source"].is_null() || !s["customer"]["default_source"].is_null();

    let situacao = match s["status"].as_str() {
        Some("trialing") if tem_meio => Situacao::Marcada,
        Some("trialing" | "incomplete") => Situacao::Espera,
        // `active` quer dizer que o período começou, e não que o dinheiro entrou. Devolver é escolha da Silvea, e não
        // deixa ninguém em atraso; contestar tira o dinheiro, e deixa.
        Some("active") => match devida {
            Some(_) if contestou => Situacao::Atrasada,
            Some(f) if entrou(f) => Situacao::Ativa,
            Some(f) if da_fatura(f, mexidos) == Aberta && !ja_entrou => Situacao::Espera,
            Some(_) => Situacao::Atrasada,
            // O teste acabou agora, e a primeira cobrança sai dentro de uma hora.
            None if !s["trial_end"].is_null() => Situacao::Marcada,
            None => Situacao::Espera,
        },
        Some("past_due" | "unpaid") => Situacao::Atrasada,
        // Parou de cobrar sem terminar: não paga mais, e pode voltar. Quem nunca pagou continua como estava.
        Some("paused") if ja_entrou => Situacao::Atrasada,
        Some("paused") => Situacao::Espera,
        Some("canceled" | "incomplete_expired") => Situacao::Cancelada,
        _ => return falha("a assinatura está numa situação que a Silvea não conhece", false),
    };

    // Desde 2025 o período mora no item, e não na assinatura.
    let vira = &item["current_period_end"];
    let cancela_em = if situacao == Situacao::Cancelada {
        dia(&s["ended_at"]).or_else(|| dia(&s["canceled_at"]))
    } else {
        dia(&s["cancel_at"]).or_else(|| (s["cancel_at_period_end"] == true).then(|| dia(vira)).flatten())
    };
    let cobra_em = match situacao {
        Situacao::Marcada => dia(&s["trial_end"]),
        Situacao::Ativa => dia(vira),
        Situacao::Atrasada => valem
            .iter()
            .filter(|f| f["status"] == "open")
            .filter_map(|f| f["next_payment_attempt"].as_i64())
            .min()
            .and_then(|t| dia(&t.into())),
        Situacao::Espera | Situacao::Cancelada => None,
    }
    .filter(|c| situacao == Situacao::Atrasada || cancela_em.is_none_or(|t| *c < t));

    let mut l = vec![];
    for f in &valem {
        let (Some(fora), Some((de, ate, acerto))) = (id(f), periodo(f)) else {
            return falha("uma fatura veio sem período", false);
        };
        let situacao = da_fatura(f, mexidos);
        let paga_em = dia(&f["status_transitions"]["paid_at"])
            .or_else(|| (f["status"] == "paid").then(|| dia(&f["created"])).flatten());
        let ver = f["hosted_invoice_url"].as_str();
        let ver = ver.filter(|u| u.starts_with("http") && u.len() <= 2000).map(str::to_owned);
        let valor = f["amount_due"].as_i64().unwrap_or(0).max(0);
        let devolvido = if situacao == Devolvida {
            valor
        } else {
            mexeu(f, mexidos).map(|m| m.1).sum::<i64>().clamp(0, valor)
        };
        l.push(Fatura { fora: fora.to_owned(), valor, devolvido, situacao, de, ate, acerto, paga_em, ver });
    }
    let pago_ate = l.iter().filter(|f| f.situacao == Paga).map(|f| f.ate).max();
    l.truncate(12);

    let como = de_que.and_then(|m| match m["type"].as_str() {
        Some("card") => Some(Como::Cartao),
        Some("boleto") => Some(Como::Boleto),
        _ => None,
    });
    let final_do_cartao =
        de_que.and_then(|m| m["card"]["last4"].as_str()).filter(|f| f.len() <= 4).map(str::to_owned);
    Ok(Foto {
        fora: fora.to_owned(),
        cliente: cliente.to_owned(),
        situacao,
        valor: preco * item["quantity"].as_i64().unwrap_or(1),
        como,
        final_do_cartao,
        pago_ate,
        cobra_em,
        cancela_em,
        vira_em: dia(vira),
        mudanca: s["metadata"]["mudanca"].as_str().and_then(|m| m.parse().ok()),
        faturas: l,
    })
}

/// Onde a gerência troca o cartão, vê os recibos e cancela. O que aparece lá se escolhe no painel do Stripe.
pub async fn portal(app: &App, c: &Conta, cliente: &str, volta: &str) -> Volta<String> {
    let campos = vec![
        ("customer", numero(cliente)?.to_owned()),
        ("return_url", volta.to_owned()),
        ("locale", "pt-BR".into()),
    ];
    match pede(app, c, Method::POST, "billing_portal/sessions", campos, None).await {
        Ok(v) => texto(&v["url"]),
        // Sem o portal salvo no painel deles, a recusa vem sem código nenhum.
        Err(Nao::Recusou { status: 400, codigo, .. }) if codigo.is_empty() => falha(SEM_PORTAL, true),
        Err(n) => Err(n.into()),
    }
}

/// Um produto em que cabe preço novo. O que a página de pagamento criou nasce arquivado, e o Stripe não aceita outro preço
/// nele: vai um igual, com o mesmo nome no recibo.
async fn a_venda(app: &App, c: &Conta, produto: &str) -> Volta<String> {
    let v = le(app, c, &format!("products/{}", numero(produto)?), vec![]).await?;
    if v["active"] != false {
        return Ok(produto.to_owned());
    }
    let nome = texto(&v["name"])?;
    let novo = escreve(app, c, "products", vec![("name", nome)], &format!("produto-de-{produto}")).await?;
    texto(&novo["id"])
}

/// Passa a cobrar outro valor da próxima vez. Nada é cobrado agora.
pub async fn muda_valor(app: &App, c: &Conta, fora: &str, valor: i64) -> Volta<()> {
    if valor <= 0 {
        return falha("o plano está sem preço", true);
    }
    let caminho = format!("subscriptions/{}", numero(fora)?);
    let s = le(app, c, &caminho, vec![]).await?;
    if matches!(s["status"].as_str(), Some("canceled" | "incomplete_expired")) {
        return falha("a assinatura já terminou", true);
    }
    let item = &s["items"]["data"][0];
    let (Some(linha), Some(preco), Some(produto)) =
        (id(item), id(&item["price"]), id(&item["price"]["product"]))
    else {
        return falha("a assinatura veio sem preço", false);
    };
    if item["price"]["unit_amount"] == valor && item["quantity"] == 1 {
        return Ok(());
    }
    let produto = a_venda(app, c, produto).await?;
    let chave = format!("valor-{linha}-{preco}-{valor}-{produto}");
    let campos = vec![
        ("items[0][id]", linha.to_owned()),
        ("items[0][quantity]", "1".into()),
        ("items[0][price_data][currency]", "brl".into()),
        ("items[0][price_data][product]", produto),
        ("items[0][price_data][unit_amount]", valor.to_string()),
        ("items[0][price_data][recurring][interval]", "month".into()),
        ("proration_behavior", "none".into()),
    ];
    // Cada mudança cria um preço novo: com o de antes na chave, ir e voltar no mesmo dia são pedidos diferentes.
    escreve(app, c, &caminho, campos, &chave).await?;
    Ok(())
}

/// Como a assinatura está, para fazer a conta de uma troca.
pub async fn agora(app: &App, c: &Conta, fora: &str) -> Volta<Agora> {
    let s = le(app, c, &format!("subscriptions/{}", numero(fora)?), vec![]).await?;
    let item = &s["items"]["data"][0];
    let (Some(linha), Some(preco), Some(produto), Some(vira)) = (
        id(item),
        item["price"]["unit_amount"].as_i64(),
        id(&item["price"]["product"]),
        hora(&item["current_period_end"]),
    ) else {
        return falha("a assinatura veio sem preço", false);
    };
    let anda = matches!(s["status"].as_str(), Some("trialing" | "active"));
    Ok(Agora {
        fora: fora.to_owned(),
        linha: linha.to_owned(),
        produto: produto.to_owned(),
        valor: preco * item["quantity"].as_i64().unwrap_or(1),
        testa: s["status"] == "trialing",
        para: !anda || s["cancel_at_period_end"] == true || !s["cancel_at"].is_null(),
        vira,
    })
}

/// Quanto sairia do cartão agora por esta troca, na conta do próprio Stripe. Não muda nada lá.
pub async fn diferenca(app: &App, c: &Conta, a: &Agora, valor: i64, em: OffsetDateTime) -> Volta<i64> {
    let campos = vec![
        ("subscription", a.fora.clone()),
        ("subscription_details[items][0][id]", a.linha.clone()),
        ("subscription_details[items][0][quantity]", "1".into()),
        ("subscription_details[items][0][price_data][currency]", "brl".into()),
        ("subscription_details[items][0][price_data][product]", a_venda(app, c, &a.produto).await?),
        ("subscription_details[items][0][price_data][unit_amount]", valor.to_string()),
        ("subscription_details[items][0][price_data][recurring][interval]", "month".into()),
        ("subscription_details[proration_behavior]", "always_invoice".into()),
        ("subscription_details[proration_date]", em.unix_timestamp().to_string()),
    ];
    let v = pede(app, c, Method::POST, "invoices/create_preview", campos, None).await?;
    // A próxima mensalidade pode vir na mesma prévia: só as linhas da diferença saem agora.
    let linhas = itens(&v["lines"]).iter().filter(|l| proporcional(l));
    Ok(linhas.filter_map(|l| l["amount"].as_i64()).sum::<i64>().max(0))
}

/// Troca o plano. Cobrando agora, ou o cartão passa e tudo vale, ou nada muda. Repetir a mesma troca não cobra outra vez.
pub async fn troca(app: &App, c: &Conta, a: &Agora, t: &Troca) -> Result<(), NaoTrocou> {
    if t.valor <= 0 {
        return Err(NaoTrocou::Recusado(Falha { porque: "o plano está sem preço".into(), de_vez: true }));
    }
    // Um produto por troca, para o recibo dizer o que a clínica passou a ter.
    let p = escreve(app, c, "products", vec![("name", t.nome.clone())], &format!("produto-{}", t.id)).await;
    // Sem o produto nada foi pedido ainda.
    let produto = p.and_then(|p| texto(&p["id"])).map_err(NaoTrocou::Recusado)?;
    let mut campos = vec![
        ("items[0][id]", a.linha.clone()),
        ("items[0][quantity]", "1".into()),
        ("items[0][price_data][currency]", "brl".into()),
        ("items[0][price_data][product]", produto),
        ("items[0][price_data][unit_amount]", t.valor.to_string()),
        ("items[0][price_data][recurring][interval]", "month".into()),
        ("metadata[mudanca]", t.id.to_string()),
    ];
    if let Some(em) = t.cobra {
        campos.push(("proration_behavior", "always_invoice".into()));
        campos.push(("proration_date", em.unix_timestamp().to_string()));
        campos.push(("payment_behavior", "error_if_incomplete".into()));
    } else {
        campos.push(("proration_behavior", "none".into()));
    }
    // Sem segunda chave depois de um erro deles: aqui há dinheiro, e quem diz se valeu é a pergunta.
    let caminho = format!("subscriptions/{}", a.fora);
    match pede(app, c, Method::POST, &caminho, campos, Some(&format!("troca-{}", t.id))).await {
        Ok(_) => Ok(()),
        Err(Nao::Recusou { status: 402, .. }) => Err(NaoTrocou::Cartao),
        Err(n) => {
            let f: Falha = n.into();
            Err(if f.de_vez { NaoTrocou::Recusado(f) } else { NaoTrocou::Talvez(f) })
        }
    }
}

/// Para de cobrar já. Não devolve o que entrou. Já cancelada não é falha.
pub async fn cancela(app: &App, c: &Conta, fora: &str) -> Volta<()> {
    let caminho = format!("subscriptions/{}", numero(fora)?);
    match pede(app, c, Method::DELETE, &caminho, vec![], None).await {
        Ok(_) => Ok(()),
        Err(n @ Nao::Recusou { status: 400 | 404, .. }) => {
            let s = le(app, c, &caminho, vec![]).await?;
            let terminou = matches!(s["status"].as_str(), Some("canceled" | "incomplete_expired"));
            if terminou { Ok(()) } else { Err(n.into()) }
        }
        Err(n) => Err(n.into()),
    }
}

/// Devolve inteiro o que entrou por esta fatura, no mesmo cartão. `devolucao` é a chave: repetir não devolve outra vez, e a
/// que já tinha sido devolvida lá não é falha. Quem chama já parou a cobrança.
pub async fn devolve(app: &App, c: &Conta, fatura: &str, devolucao: uuid::Uuid) -> Volta<()> {
    let caminho = format!("invoices/{}", numero(fatura)?);
    let f = le(app, c, &caminho, vec![("expand[0]", "payments".into())]).await?;
    let pagos = itens(&f["payments"]).iter().filter(|p| p["status"] == "paid");
    let pis: Vec<&str> = pagos.filter_map(|p| id(&p["payment"]["payment_intent"])).collect();
    if pis.is_empty() {
        return falha("esta mensalidade não tem pagamento para devolver", true);
    }
    for pi in pis {
        let campos = vec![
            ("payment_intent", pi.to_owned()),
            ("reason", "requested_by_customer".into()),
            ("metadata[devolucao]", devolucao.to_string()),
        ];
        let chave = format!("devolucao-{devolucao}-{pi}");
        match pede(app, c, Method::POST, "refunds", campos, Some(&chave)).await {
            Ok(r) if matches!(r["status"].as_str(), Some("failed" | "canceled")) => {
                return falha("o banco do cartão não aceitou a devolução", true);
            }
            Ok(_) => {}
            Err(Nao::Recusou { codigo, .. }) if codigo == "charge_already_refunded" => {}
            Err(n) => return Err(n.into()),
        }
    }
    Ok(())
}

/// O aviso veio mesmo do Stripe, e agora? Confere o corpo como chegou, antes de ler qualquer coisa dele. O cabeçalho é
/// `t=<hora>,v1=<hex>`, com um `v1` para cada segredo que vale durante a troca, e outras partes que não provam nada.
#[must_use]
pub fn confere_aviso(segredo: &str, corpo: &[u8], cabecalho: &str, agora: OffsetDateTime) -> Option<Aviso> {
    // Sem segredo, qualquer um saberia assinar.
    if segredo.is_empty() || cabecalho.len() > 4000 {
        return None;
    }
    let partes = || cabecalho.split(',').filter_map(|p| p.trim().split_once('='));
    let t = partes().find(|(k, _)| *k == "t")?.1;
    let mut m = Hmac::<Sha256>::new_from_slice(segredo.as_bytes()).ok()?;
    m.update(t.as_bytes());
    m.update(b".");
    m.update(corpo);
    // `verify_slice` leva o mesmo tempo para qualquer engano.
    let certo = partes()
        .filter(|(k, _)| *k == "v1")
        .any(|(_, h)| hexa(h).is_some_and(|h| m.clone().verify_slice(&h).is_ok()));
    let passou = agora.unix_timestamp().checked_sub(t.parse().ok()?)?;
    if !certo || !(-TOLERANCIA_S..=TOLERANCIA_S).contains(&passou) {
        return None;
    }
    let v: Value = serde_json::from_slice(corpo).ok()?;
    let objeto = &v["data"]["object"];
    let cliente = if objeto["object"] == "customer" { id(objeto) } else { id(&objeto["customer"]) };
    Some(Aviso {
        evento: id(&v["id"])?.to_owned(),
        tipo: v["type"].as_str().filter(|t| !t.is_empty())?.chars().take(100).collect(),
        cliente: cliente.map(str::to_owned),
    })
}

fn hexa(t: &str) -> Option<Vec<u8>> {
    if t.len() != 64 || !t.is_ascii() {
        return None;
    }
    (0..64).step_by(2).map(|i| u8::from_str_radix(&t[i..i + 2], 16).ok()).collect()
}

#[cfg(test)]
mod testes;
