#![allow(clippy::unwrap_used, clippy::panic, dead_code)]
//! O Stripe de mentira dos testes. Fala só o que a Silvea usa, no formato da versão 2026-12-16.endive, e recusa campo que
//! o de verdade não conhece. Tem relógio próprio: começa agora e só anda quando o teste manda.
//!
//! ```ignore
//! let s = Stripe::liga().await;
//! s.guarda(&banca).await;                      // a cobrança ligada no painel, apontando para cá
//! // ... a rota abre a página, e o banco guarda `fora`
//! let assinatura = s.paga(&fora);              // a pessoa pagou com o cartão 4242 (ou `emite_boleto`, `desiste`)
//! s.avanca_mes(&assinatura);                   // fim do teste ou do mês: cobra de novo
//! s.falha_a_proxima(&assinatura);              // a cobrança seguinte não passa: `avanca_mes` deixa atrasada
//! s.paga_o_atraso(&assinatura);
//! s.cancela(&assinatura);                      // já. `cancela_no_fim` é o botão do portal
//! s.fora_do_ar(true);
//! let (corpo, cabecalho) = s.aviso("invoice.paid", &assinatura); // mande em `Stripe-Signature`
//! ```
//! `cobra` separado de `vira` mostra a hora em que o mês virou e a fatura ainda é rascunho.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard},
};

use apoio::Banca;
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{HeaderMap, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use hmac::{Hmac, KeyInit as _, Mac as _};
use nucleo::saida::Url;
use serde_json::{Value, json};
use time::{OffsetDateTime, util::days_in_month};

pub const CHAVE: &str = "chave-de-mentira";
pub const SEGREDO: &str = "segredo-de-mentira";
pub const VERSAO: &str = "2026-12-16.endive";
const DIA: i64 = 86_400;

type Campos = Vec<(String, String)>;
type Resultado = Result<Value, (u16, Value)>;

#[derive(Debug, Clone)]
pub struct Chegou {
    pub metodo: String,
    pub caminho: String,
    pub campos: Campos,
}
impl Chegou {
    pub fn campo(&self, qual: &str) -> Option<&str> {
        campo(&self.campos, qual)
    }
}

#[derive(Default)]
struct Mundo {
    n: u32,
    agora: i64,
    fora_do_ar: bool,
    recusa_devolver: bool,
    sem_permissao: bool,
    /// Só o que começa com um destes caminhos é negado.
    nega: Vec<&'static str>,
    sem_portal: bool,
    /// Como o portal deixa cancelar: `at_period_end`, `immediately` ou nada.
    cancela_no: Option<&'static str>,
    /// Os endereços de aviso cadastrados.
    avisos: Vec<Value>,
    tropeca: u32,
    engole: u32,
    /// Clientes, páginas, assinaturas e meios de pagamento, pelo número.
    coisas: BTreeMap<String, Value>,
    faturas: Vec<Value>,
    pagamentos: Vec<Value>,
    contestacoes: Vec<Value>,
    recusa: HashSet<String>,
    repetidos: HashMap<String, (String, u16, Value)>,
    /// As chaves de pedidos que ainda não terminaram.
    andando: HashSet<String>,
    chegou: Vec<Chegou>,
}

#[derive(Clone)]
pub struct Stripe {
    pub endereco: String,
    m: Arc<Mutex<Mundo>>,
}

fn campo<'a>(c: &'a Campos, qual: &str) -> Option<&'a str> {
    c.iter().find(|(k, _)| k == qual).map(|(_, v)| v.as_str())
}

fn nao(status: u16, tipo: &str, codigo: &str, param: &str, fala: &str) -> (u16, Value) {
    (status, json!({ "error": { "type": tipo, "code": codigo, "param": param, "message": fala } }))
}
fn invalido(codigo: &str, param: &str) -> (u16, Value) {
    nao(400, "invalid_request_error", codigo, param, "Invalid request.")
}
fn nao_achou(id: &str) -> (u16, Value) {
    nao(404, "invalid_request_error", "resource_missing", "id", &format!("No such object: '{id}'"))
}

/// O mesmo dia do mês que vem, ou o último, quando ele não existe.
fn mes_que_vem(ts: i64, dia: u8) -> i64 {
    let t = OffsetDateTime::from_unix_timestamp(ts).unwrap();
    let mes = t.month().next();
    let ano = t.year() + i32::from(t.month() == time::Month::December);
    let d = time::Date::from_calendar_date(ano, mes, dia.min(days_in_month(mes, ano))).unwrap();
    t.replace_date(d).unix_timestamp()
}

/// As duas linhas de uma troca no meio do mês: devolve o que sobra do preço de antes e cobra o mesmo pedaço do novo.
fn acerto(item: &Value, novo: i64, em: i64) -> Result<Vec<Value>, (u16, Value)> {
    let (de, ate) =
        (item["current_period_start"].as_i64().unwrap(), item["current_period_end"].as_i64().unwrap());
    if !(de..ate).contains(&em) {
        return Err(invalido("", "proration_date"));
    }
    let pedaco = |v: i64| (v * (ate - em) + (ate - de) / 2) / (ate - de);
    let linha = |valor: i64| {
        json!({ "id": "il_acerto", "object": "line_item", "amount": valor, "currency": "brl", "quantity": 1,
            "period": { "start": em, "end": ate },
            "parent": { "type": "subscription_item_details", "invoice_item_details": null,
                "subscription_item_details": { "subscription_item": item["id"], "proration": true } } })
    };
    Ok(vec![linha(-pedaco(item["price"]["unit_amount"].as_i64().unwrap())), linha(pedaco(novo))])
}

fn lista(url: &str, data: Vec<Value>, c: &Campos) -> Value {
    let limite: usize = campo(c, "limit").map_or(10, |l| l.parse().unwrap());
    json!({ "object": "list", "url": url, "has_more": data.len() > limite,
        "data": data.into_iter().take(limite).collect::<Vec<_>>() })
}

/// O que começa com `_` é daqui, e não sai. É assim que `payments` só aparece para quem pede.
fn sem_o_de_dentro(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.retain(|k, _| !k.starts_with('_'));
            o.values_mut().for_each(sem_o_de_dentro);
        }
        Value::Array(l) => l.iter_mut().for_each(sem_o_de_dentro),
        _ => {}
    }
}

impl Mundo {
    fn id(&mut self, prefixo: &str) -> String {
        self.n += 1;
        format!("{prefixo}_mentira{:06}", self.n)
    }
    fn acha(&self, id: &str) -> Option<Value> {
        let na = |l: &[Value]| l.iter().find(|v| v["id"] == id).cloned();
        self.coisas
            .get(id)
            .cloned()
            .or_else(|| na(&self.faturas))
            .or_else(|| na(&self.pagamentos))
            .or_else(|| self.pagamentos.iter().map(|p| p["_cobranca"].clone()).find(|c| c["id"] == id))
    }
    /// Produto arquivado não aceita preço novo, e a recusa vem sem código.
    fn a_venda(&self, produto: &str, campo: &str) -> Result<(), (u16, Value)> {
        match self.coisas.get(produto).filter(|v| v["object"] == "product") {
            None => Err(invalido("resource_missing", campo)),
            Some(v) if v["active"] == false => Err(invalido("", campo)),
            Some(_) => Ok(()),
        }
    }
    fn uma(&mut self, id: &str) -> &mut Value {
        self.coisas.get_mut(id).unwrap_or_else(|| panic!("o Stripe de mentira não tem {id}"))
    }

    fn expande(&self, v: &mut Value, partes: &[&str]) {
        if let Value::Array(l) = v {
            l.iter_mut().for_each(|x| self.expande(x, partes));
            return;
        }
        let Some((&k, resto)) = partes.split_first() else { return };
        if !v.is_object() {
            return;
        }
        if k == "payments" && v["_payments"].is_object() {
            v["payments"] = v["_payments"].clone();
        }
        if let Some(o) = v[k].as_str().and_then(|id| self.acha(id)) {
            v[k] = o;
        }
        self.expande(&mut v[k], resto);
    }

    fn atende(&mut self, metodo: &str, caminho: &str, c: &Campos) -> Resultado {
        let partes: Vec<&str> = caminho.trim_start_matches("/v1/").split('/').collect();
        let so = |aceitos: &[&str]| match c.iter().find(|(k, _)| {
            !aceitos.contains(&k.as_str()) && !k.starts_with("expand[") && !k.starts_with("metadata[")
        }) {
            Some((k, _)) => Err(invalido("parameter_unknown", k)),
            None => Ok(()),
        };
        let do_tipo = |m: &Self, tipo: &str| -> Vec<Value> {
            m.coisas.values().rev().filter(|v| v["object"] == tipo).cloned().collect()
        };
        match (metodo, partes.as_slice()) {
            ("POST", ["customers"]) => {
                so(&["name", "email"])?;
                let id = self.id("cus");
                let v = json!({ "id": id, "object": "customer", "created": self.agora, "name": campo(c, "name"),
                    "email": campo(c, "email"), "default_source": null, "livemode": false,
                    "invoice_settings": { "default_payment_method": null } });
                self.coisas.insert(id, v.clone());
                Ok(v)
            }
            ("POST", ["customers", id]) => {
                so(&["email"])?;
                let v = self.coisas.get_mut(*id).ok_or_else(|| nao_achou(id))?;
                v["email"] = campo(c, "email").into();
                Ok(v.clone())
            }
            ("POST", ["refunds"]) => {
                so(&["payment_intent", "reason"])?;
                let pi = campo(c, "payment_intent").unwrap_or_default();
                let p = self.pagamentos.iter_mut().find(|p| p["id"] == pi);
                let p = p.ok_or_else(|| invalido("resource_missing", "payment_intent"))?;
                let k = &mut p["_cobranca"];
                if k["refunded"] == true {
                    return Err(invalido("charge_already_refunded", "payment_intent"));
                }
                assert_eq!(k["paid"], true, "não há o que devolver");
                if self.recusa_devolver {
                    let id = self.id("re");
                    return Ok(
                        json!({ "id": id, "object": "refund", "payment_intent": pi, "status": "failed" }),
                    );
                }
                k["refunded"] = true.into();
                k["amount_refunded"] = k["amount"].clone();
                let valor = k["amount"].clone();
                let id = self.id("re");
                Ok(
                    json!({ "id": id, "object": "refund", "amount": valor, "payment_intent": pi, "status": "succeeded" }),
                )
            }
            ("GET", ["refunds"]) => Ok(lista(caminho, vec![], c)),
            ("GET", ["webhook_endpoints"]) => Ok(lista(caminho, self.avisos.clone(), c)),
            ("GET", ["invoices", id]) => {
                self.faturas.iter().find(|f| f["id"] == *id).cloned().ok_or_else(|| nao_achou(id))
            }
            ("POST", ["checkout", "sessions"]) => {
                so(&[
                    "mode",
                    "customer",
                    "client_reference_id",
                    "locale",
                    "success_url",
                    "cancel_url",
                    "expires_at",
                    "allowed_payment_method_types[0]",
                    "allowed_payment_method_types[1]",
                    "line_items[0][quantity]",
                    "line_items[0][price_data][currency]",
                    "line_items[0][price_data][unit_amount]",
                    "line_items[0][price_data][recurring][interval]",
                    "line_items[0][price_data][product_data][name]",
                    "subscription_data[trial_end]",
                    "custom_text[submit][message]",
                ])?;
                assert!(campo(c, "custom_text[submit][message]").is_none_or(|t| t.chars().count() <= 1200));
                self.abre(c)
            }
            ("GET", ["checkout", "sessions"]) => Ok(lista(caminho, do_tipo(self, "checkout.session"), c)),
            ("GET", ["checkout", "sessions", id]) => {
                let agora = self.agora;
                let p = self.coisas.get_mut(*id).ok_or_else(|| nao_achou(id))?;
                if p["status"] == "open" && p["expires_at"].as_i64().unwrap() <= agora {
                    p["status"] = "expired".into();
                    p["url"] = Value::Null;
                }
                Ok(p.clone())
            }
            ("POST", ["checkout", "sessions", id, "expire"]) => {
                let p = self.coisas.get_mut(*id).ok_or_else(|| nao_achou(id))?;
                if p["status"] != "open" {
                    return Err(invalido("", "session"));
                }
                p["status"] = "expired".into();
                p["url"] = Value::Null;
                Ok(p.clone())
            }
            ("GET", ["customers"]) => Ok(lista(caminho, do_tipo(self, "customer"), c)),
            ("GET", ["subscriptions"]) => Ok(lista(caminho, do_tipo(self, "subscription"), c)),
            ("GET", ["subscriptions", id]) => self.coisas.get(*id).cloned().ok_or_else(|| nao_achou(id)),
            ("POST", ["products"]) => {
                so(&["name"])?;
                let nome = campo(c, "name").ok_or_else(|| invalido("parameter_missing", "name"))?;
                let id = self.id("prod");
                let v = json!({ "id": id, "object": "product", "active": true, "name": nome, "created": self.agora });
                self.coisas.insert(id, v.clone());
                Ok(v)
            }
            ("GET", ["products", id]) => self.coisas.get(*id).cloned().ok_or_else(|| nao_achou(id)),
            ("GET", ["products"]) => Ok(lista(caminho, do_tipo(self, "product"), c)),
            ("POST", ["invoices", "create_preview"]) => {
                const D: &str = "subscription_details";
                let s = campo(c, "subscription").and_then(|id| self.coisas.get(id)).cloned();
                let s = s.ok_or_else(|| invalido("resource_missing", "subscription"))?;
                let item = &s["items"]["data"][0];
                assert_eq!(campo(c, &format!("{D}[proration_behavior]")), Some("always_invoice"));
                let de_que = campo(c, &format!("{D}[items][0][price_data][product]")).unwrap_or_default();
                if item["id"] != campo(c, &format!("{D}[items][0][id]")).unwrap_or("") || de_que.is_empty() {
                    return Err(invalido("resource_missing", "subscription_details[items][0]"));
                }
                self.a_venda(de_que, "subscription_details[items][0][price_data][product]")?;
                let novo =
                    campo(c, &format!("{D}[items][0][price_data][unit_amount]")).unwrap().parse().unwrap();
                let em = campo(c, &format!("{D}[proration_date]")).unwrap().parse().unwrap();
                let mut linhas = acerto(item, novo, em)?;
                // A próxima mensalidade vem junto na prévia, e não é o que se cobra agora.
                linhas.push(json!({ "id": "il_adiante", "object": "line_item", "amount": novo, "currency": "brl",
                    "parent": { "type": "subscription_item_details", "subscription_item_details": { "proration": false } } }));
                let total: i64 = linhas.iter().map(|l| l["amount"].as_i64().unwrap()).sum();
                Ok(
                    json!({ "id": "upcoming_in_mentira", "object": "invoice", "total": total, "amount_due": total,
                    "lines": { "object": "list", "has_more": false, "data": linhas } }),
                )
            }
            ("POST", ["subscriptions", id]) => {
                so(&[
                    "items[0][id]",
                    "items[0][quantity]",
                    "items[0][price_data][currency]",
                    "items[0][price_data][product]",
                    "items[0][price_data][unit_amount]",
                    "items[0][price_data][recurring][interval]",
                    "proration_behavior",
                    "proration_date",
                    "payment_behavior",
                ])?;
                let s = self.coisas.get(*id).cloned().ok_or_else(|| nao_achou(id))?;
                let item = &s["items"]["data"][0];
                if s["status"] == "canceled" || item["id"] != campo(c, "items[0][id]").unwrap_or("") {
                    return Err(invalido("resource_missing", "items[0][id]"));
                }
                let produto = campo(c, "items[0][price_data][product]").unwrap().to_owned();
                self.a_venda(&produto, "items[0][price_data][product]")?;
                let novo: i64 = campo(c, "items[0][price_data][unit_amount]").unwrap().parse().unwrap();
                match campo(c, "proration_behavior") {
                    // Sem isto, o de verdade cobra ou devolve a diferença do mês que já começou.
                    Some("none") => assert_eq!(campo(c, "proration_date"), None),
                    Some("always_invoice") => {
                        // Sem isto, o cartão que não passa deixa a assinatura trocada e em atraso.
                        assert_eq!(campo(c, "payment_behavior"), Some("error_if_incomplete"));
                        let em = campo(c, "proration_date").unwrap().parse().unwrap();
                        let linhas = acerto(item, novo, em)?;
                        if self.recusa.remove(*id) {
                            return Err(nao(
                                402,
                                "card_error",
                                "card_declined",
                                "",
                                "Your card was declined.",
                            ));
                        }
                        let total = linhas.iter().map(|l| l["amount"].as_i64().unwrap()).sum();
                        self.fatura(id, total, "subscription_update");
                        self.faturas.last_mut().unwrap()["lines"]["data"] = linhas.into();
                        self.cobra(id);
                    }
                    outro => panic!("proration_behavior {outro:?}"),
                }
                let preco = self.id("price");
                let s = self.uma(id);
                for (k, v) in c {
                    if let Some(k) = k.strip_prefix("metadata[").and_then(|k| k.strip_suffix(']')) {
                        s["metadata"][k] = v.clone().into();
                    }
                }
                let p = &mut s["items"]["data"][0]["price"];
                (p["id"], p["product"], p["unit_amount"]) = (preco.into(), produto.into(), novo.into());
                let feito = s.clone();
                // Valeu lá, e a resposta se perdeu.
                if self.engole > 0 {
                    self.engole -= 1;
                    return Err((500, json!({ "error": { "type": "api_error", "message": "oops" } })));
                }
                Ok(feito)
            }
            ("DELETE", ["subscriptions", id]) => {
                if self.coisas.get(*id).is_none_or(|s| s["status"] == "canceled") {
                    return Err(nao_achou(id));
                }
                self.encerra(id);
                Ok(self.coisas[*id].clone())
            }
            ("GET", ["invoices"]) => {
                let l = self.faturas.iter().rev();
                let de = campo(c, "subscription");
                let l = l.filter(|f| de.is_none_or(|d| f["_assinatura"] == d)).cloned().collect();
                Ok(lista(caminho, l, c))
            }
            ("GET", ["payment_intents"]) => {
                let l = self.pagamentos.iter().rev();
                let de = campo(c, "customer");
                let l = l.filter(|p| de.is_none_or(|d| p["customer"] == d)).cloned().collect();
                Ok(lista(caminho, l, c))
            }
            ("GET", ["disputes"]) => {
                let l = self.contestacoes.iter().rev();
                let de = campo(c, "payment_intent");
                let l = l.filter(|d| de.is_none_or(|p| d["payment_intent"] == p)).cloned().collect();
                Ok(lista(caminho, l, c))
            }
            ("GET", ["billing_portal", "configurations"]) => {
                let uma = json!({ "id": "bpc_mentira", "object": "billing_portal.configuration", "active": true,
                    "is_default": true, "features": { "subscription_cancel": {
                        "enabled": self.cancela_no.is_some(), "mode": self.cancela_no.unwrap_or("at_period_end") } } });
                Ok(lista(caminho, if self.sem_portal { vec![] } else { vec![uma] }, c))
            }
            ("POST", ["billing_portal", "sessions"]) => {
                so(&["customer", "return_url", "locale"])?;
                let cliente = campo(c, "customer").unwrap_or_default();
                if self.sem_portal {
                    return Err(nao(
                        400,
                        "invalid_request_error",
                        "",
                        "",
                        "No configuration provided and your default configuration has not been created.",
                    ));
                }
                if !self.coisas.contains_key(cliente) {
                    return Err(invalido("resource_missing", "customer"));
                }
                let id = self.id("bps");
                Ok(
                    json!({ "id": id, "object": "billing_portal.session", "customer": cliente, "created": self.agora,
                    "url": format!("https://portal.exemplo/{id}"), "return_url": campo(c, "return_url") }),
                )
            }
            _ => Err(nao(404, "invalid_request_error", "", "", "Unrecognized request URL")),
        }
    }

    fn abre(&mut self, c: &Campos) -> Resultado {
        let de = |k: &str| campo(c, k).ok_or_else(|| invalido("parameter_missing", k));
        let cliente = de("customer")?;
        if !self.coisas.contains_key(cliente) {
            return Err(invalido("resource_missing", "customer"));
        }
        if de("mode")? != "subscription"
            || de("line_items[0][price_data][currency]")? != "brl"
            || de("line_items[0][price_data][recurring][interval]")? != "month"
            || de("line_items[0][quantity]")? != "1"
        {
            return Err(invalido("parameter_invalid", "mode"));
        }
        let valor: i64 = de("line_items[0][price_data][unit_amount]")?.parse().unwrap();
        let fim_do_teste: Option<i64> = campo(c, "subscription_data[trial_end]").map(|t| t.parse().unwrap());
        if fim_do_teste.is_some_and(|t| t < self.agora + 2 * DIA) {
            return Err(invalido("", "subscription_data[trial_end]"));
        }
        let id = self.id("cs");
        let v = json!({
            "id": id, "object": "checkout.session", "mode": "subscription", "status": "open", "payment_status": "unpaid",
            "customer": cliente, "subscription": null, "invoice": null, "created": self.agora,
            "expires_at": campo(c, "expires_at").map_or(self.agora + DIA, |t| t.parse().unwrap()),
            "client_reference_id": campo(c, "client_reference_id"), "locale": campo(c, "locale"),
            "success_url": de("success_url")?, "cancel_url": campo(c, "cancel_url"), "livemode": false,
            "payment_method_types": [campo(c, "allowed_payment_method_types[0]").unwrap_or("card")],
            "url": format!("https://pagina.exemplo/c/pay/{id}"),
            "_valor": valor, "_teste": fim_do_teste, "_diz": campo(c, "custom_text[submit][message]"), "_plano": de("line_items[0][price_data][product_data][name]")?,
        });
        self.coisas.insert(id, v.clone());
        Ok(v)
    }

    fn conclui(&mut self, pagina: &str, boleto: bool) -> String {
        let p = self.uma(pagina).clone();
        assert_eq!(p["status"], "open", "a página já fechou");
        let (id, item, preco, produto, meio) =
            (self.id("sub"), self.id("si"), self.id("price"), self.id("prod"), self.id("pm"));
        let agora = self.agora;
        let ancora = p["_teste"].as_i64().unwrap_or(agora);
        let testa = ancora > agora;
        let dia = OffsetDateTime::from_unix_timestamp(ancora).unwrap().day();
        let fim = if testa { ancora } else { mes_que_vem(agora, dia) };
        let de_que = if boleto {
            json!({ "id": meio, "object": "payment_method", "type": "boleto", "boleto": { "tax_id": "00000000000" } })
        } else {
            json!({ "id": meio, "object": "payment_method", "type": "card", "card": { "brand": "visa", "last4": "4242" } })
        };
        self.coisas.insert(meio.clone(), de_que);
        // O que a página cria nasce arquivado.
        let v = json!({ "id": produto, "object": "product", "active": false, "name": p["_plano"], "created": agora });
        self.coisas.insert(produto.clone(), v);
        let item = json!({
            "id": item, "object": "subscription_item", "quantity": 1, "subscription": id,
            "current_period_start": agora, "current_period_end": fim,
            "price": { "id": preco, "object": "price", "active": true, "currency": "brl", "product": produto,
                "type": "recurring", "unit_amount": p["_valor"],
                "recurring": { "interval": "month", "interval_count": 1, "usage_type": "licensed" } },
        });
        let s = json!({
            "id": id, "object": "subscription", "status": if testa { "trialing" } else { "active" },
            "billing_cycle_anchor": ancora, "created": agora, "start_date": agora, "currency": "brl",
            "customer": p["customer"], "default_payment_method": meio, "default_source": null,
            "cancel_at": null, "cancel_at_period_end": false, "canceled_at": null, "ended_at": null,
            "collection_method": "charge_automatically", "latest_invoice": null, "livemode": false,
            "pause_collection": null, "metadata": {}, "trial_start": testa.then_some(agora), "trial_end": testa.then_some(ancora),
            "items": { "object": "list", "has_more": false, "total_count": 1, "data": [item] },
        });
        self.coisas.insert(id.clone(), s);
        self.fatura(&id, if testa { 0 } else { p["_valor"].as_i64().unwrap() }, "subscription_create");
        self.cobra(&id);
        let p = self.uma(pagina);
        p["status"] = "complete".into();
        p["payment_status"] = if boleto && !testa { "unpaid" } else { "paid" }.into();
        p["subscription"] = id.clone().into();
        p["url"] = Value::Null;
        id
    }

    /// Um rascunho para o período em que a assinatura está agora.
    fn fatura(&mut self, assinatura: &str, valor: i64, motivo: &str) {
        let (id, linha, paga, pi) = (self.id("in"), self.id("il"), self.id("inpay"), self.id("pi"));
        let agora = self.agora;
        let s = self.uma(assinatura);
        let item = s["items"]["data"][0].clone();
        let cliente = s["customer"].clone();
        s["latest_invoice"] = id.clone().into();
        let pagamento = json!({ "id": paga, "object": "invoice_payment", "amount_paid": null, "amount_requested": valor,
            "invoice": id, "is_default": true, "status": "open",
            "payment": { "type": "payment_intent", "payment_intent": pi } });
        let linha = json!({ "id": linha, "object": "line_item", "amount": valor, "currency": "brl", "quantity": 1,
            "period": { "start": item["current_period_start"], "end": item["current_period_end"] },
            "parent": { "type": "subscription_item_details", "invoice_item_details": null,
                "subscription_item_details": { "subscription": assinatura, "subscription_item": item["id"],
                    "invoice_item": null, "proration": false } } });
        self.faturas.push(json!({
            "id": id, "object": "invoice", "status": "draft", "billing_reason": motivo, "created": agora,
            "customer": cliente, "currency": "brl", "amount_due": valor, "amount_paid": 0, "amount_remaining": valor,
            "total": valor, "attempt_count": 0, "attempted": false, "auto_advance": true,
            "automatically_finalizes_at": agora + 3600, "next_payment_attempt": agora + 3600,
            "hosted_invoice_url": null, "period_start": agora, "period_end": agora,
            "status_transitions": { "finalized_at": null, "marked_uncollectible_at": null, "paid_at": null, "voided_at": null },
            "parent": { "type": "subscription_details", "quote_details": null,
                "subscription_details": { "subscription": assinatura, "metadata": {} } },
            "lines": { "object": "list", "has_more": false, "total_count": 1, "data": [linha] },
            "_assinatura": assinatura, "_pi": pi,
            "_payments": { "object": "list", "has_more": false, "url": "/v1/invoice_payments",
                "data": if valor > 0 { vec![pagamento] } else { vec![] } },
        }));
    }

    /// Fecha o rascunho mais novo e tenta receber.
    fn cobra(&mut self, assinatura: &str) {
        let passa = !self.recusa.remove(assinatura);
        let s = self.uma(assinatura).clone();
        let boleto =
            s["default_payment_method"].as_str().and_then(|m| self.acha(m)).unwrap()["type"] == "boleto";
        let agora = self.agora;
        let cobranca = self.id("ch");
        let f = self.faturas.iter_mut().rev().find(|f| f["_assinatura"] == assinatura).unwrap();
        assert_eq!(f["status"], "draft", "não há rascunho para cobrar");
        let id = f["id"].as_str().unwrap().to_owned();
        f["status"] = "open".into();
        f["status_transitions"]["finalized_at"] = agora.into();
        f["automatically_finalizes_at"] = Value::Null;
        f["hosted_invoice_url"] = format!("https://recibo.exemplo/i/{id}").into();
        f["next_payment_attempt"] = Value::Null;
        if f["total"] == 0 {
            f["status"] = "paid".into();
            f["status_transitions"]["paid_at"] = agora.into();
            return;
        }
        f["attempted"] = true.into();
        f["attempt_count"] = 1.into();
        self.pagamentos.push(json!({ "id": f["_pi"], "object": "payment_intent", "amount": f["total"], "created": agora,
            "currency": "brl", "customer": s["customer"], "latest_charge": cobranca,
            "status": if boleto { "requires_action" } else { "requires_payment_method" },
            "_cobranca": { "id": cobranca, "object": "charge", "amount": f["total"], "amount_refunded": 0, "currency": "brl",
                "customer": s["customer"], "disputed": false, "refunded": false, "paid": false,
                "payment_intent": f["_pi"], "status": if boleto { "pending" } else { "failed" } } }));
        if !passa {
            f["next_payment_attempt"] = (agora + 3 * DIA).into();
            self.uma(assinatura)["status"] = "past_due".into();
        } else if !boleto {
            self.recebe(assinatura);
        }
    }

    /// Tudo o que estava aberto entrou.
    fn recebe(&mut self, assinatura: &str) {
        let agora = self.agora;
        for f in self.faturas.iter_mut().filter(|f| f["_assinatura"] == assinatura && f["status"] == "open") {
            f["status"] = "paid".into();
            f["amount_paid"] = f["amount_due"].clone();
            f["amount_remaining"] = 0.into();
            f["next_payment_attempt"] = Value::Null;
            f["status_transitions"]["paid_at"] = agora.into();
            f["_payments"]["data"][0]["status"] = "paid".into();
            f["_payments"]["data"][0]["amount_paid"] = f["amount_due"].clone();
            let p = self.pagamentos.iter_mut().find(|p| p["id"] == f["_pi"]).unwrap();
            p["status"] = "succeeded".into();
            p["_cobranca"]["status"] = "succeeded".into();
            p["_cobranca"]["paid"] = true.into();
        }
        self.uma(assinatura)["status"] = "active".into();
    }

    fn encerra(&mut self, assinatura: &str) {
        let agora = self.agora;
        let s = self.uma(assinatura);
        s["status"] = "canceled".into();
        s["ended_at"] = agora.into();
        if s["canceled_at"].is_null() {
            s["canceled_at"] = agora.into();
        }
        for f in self.faturas.iter_mut().filter(|f| f["_assinatura"] == assinatura) {
            f["next_payment_attempt"] = Value::Null;
        }
    }

    /// A cobrança do pagamento de uma fatura, para mexer nela.
    fn cobranca_de(&mut self, fatura: &str) -> &mut Value {
        let pi = self.faturas.iter().find(|f| f["id"] == fatura).unwrap()["_pi"].clone();
        &mut self.pagamentos.iter_mut().find(|p| p["id"] == pi).unwrap()["_cobranca"]
    }
}

async fn porta(
    State(mundo): State<Arc<Mutex<Mundo>>>,
    metodo: Method,
    uri: Uri,
    h: HeaderMap,
    corpo: Bytes,
) -> Response {
    let mut chave = None;
    let r = responde(&mut mundo.lock().unwrap(), &metodo, &uri, &h, &corpo, &mut chave);
    if let Some(k) = chave {
        // Enquanto trabalha, a chave fica ocupada.
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        mundo.lock().unwrap().andando.remove(&k);
    }
    r
}

/// `ocupa` recebe a chave que fica ocupada enquanto o pedido anda.
fn responde(
    m: &mut Mundo,
    metodo: &Method,
    uri: &Uri,
    h: &HeaderMap,
    corpo: &Bytes,
    ocupa: &mut Option<String>,
) -> Response {
    let resposta = |status: u16, mut v: Value| {
        sem_o_de_dentro(&mut v);
        let tipo = [(header::CONTENT_TYPE, "application/json")];
        (StatusCode::from_u16(status).unwrap(), tipo, v.to_string()).into_response()
    };
    let texto = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let bruto = if *metodo == Method::POST {
        String::from_utf8(corpo.to_vec()).unwrap()
    } else {
        uri.query().unwrap_or_default().to_owned()
    };
    let campos: Campos =
        Url::parse(&format!("http://x/?{bruto}")).unwrap().query_pairs().into_owned().collect();
    m.chegou.push(Chegou {
        metodo: metodo.to_string(),
        caminho: uri.path().to_owned(),
        campos: campos.clone(),
    });
    if m.fora_do_ar {
        return resposta(503, json!({ "error": { "type": "api_error", "message": "down" } }));
    }
    if texto("authorization") != format!("Bearer {CHAVE}") {
        // O de verdade devolve um pedaço da chave na mensagem.
        let (s, v) = nao(401, "invalid_request_error", "", "", "Invalid API Key provided: chave-er****rada");
        return resposta(s, v);
    }
    let caminho = uri.path().trim_start_matches("/v1/");
    if m.sem_permissao || m.nega.iter().any(|n| caminho.starts_with(n)) {
        let (s, v) = nao(403, "invalid_request_error", "", "", "The provided key does not have access.");
        return resposta(s, v);
    }
    assert_eq!(texto("stripe-version"), VERSAO);
    if *metodo == Method::POST {
        assert_eq!(texto("content-type"), "application/x-www-form-urlencoded");
    }
    let chave = texto("idempotency-key").to_owned();
    // Dois pedidos com a mesma chave ao mesmo tempo: o de verdade recusa o segundo, em vez de esperar o primeiro.
    if m.andando.contains(&chave) {
        let (s, v) = nao(409, "invalid_request_error", "idempotency_key_in_use", "", "Try again later.");
        return resposta(s, v);
    }
    if let Some((antes, status, v)) = m.repetidos.get(&chave) {
        return if *antes == format!("{} {bruto}", uri.path()) {
            resposta(*status, v.clone())
        } else {
            let (s, v) =
                nao(400, "idempotency_error", "", "", "Keys can only be used with the same parameters.");
            resposta(s, v)
        };
    }
    let mut feito = if *metodo == Method::POST && m.tropeca > 0 {
        m.tropeca -= 1;
        Err((500, json!({ "error": { "type": "api_error", "message": "oops" } })))
    } else {
        m.atende(metodo.as_str(), uri.path(), &campos)
    };
    if let Ok(v) = &mut feito {
        for (_, o_que) in campos.iter().filter(|(k, _)| k.starts_with("expand[")) {
            let partes: Vec<&str> = o_que.split('.').collect();
            if partes.len() > 4 {
                let (s, v) = invalido("", "expand");
                return resposta(s, v);
            }
            m.expande(v, &partes);
        }
    }
    let (status, v) = feito.map_or_else(|e| e, |v| (200, v));
    if *metodo == Method::POST && !chave.is_empty() {
        m.andando.insert(chave.clone());
        *ocupa = Some(chave.clone());
        // O de verdade guarda a primeira resposta, de erro também. Só não guarda o pedido que nem começou: campo que falta
        // ou que ele não conhece.
        let codigo = v["error"]["code"].as_str().unwrap_or_default();
        if !codigo.starts_with("parameter_") {
            m.repetidos.insert(chave, (format!("{} {bruto}", uri.path()), status, v.clone()));
        }
    }
    resposta(status, v)
}

impl Stripe {
    pub async fn liga() -> Self {
        let porta_tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endereco = format!("http://{}", porta_tcp.local_addr().unwrap());
        let mundo = Mundo {
            agora: OffsetDateTime::now_utc().unix_timestamp(),
            cancela_no: Some("at_period_end"),
            ..Mundo::default()
        };
        let m = Arc::new(Mutex::new(mundo));
        let rotas = Router::new().fallback(porta).with_state(m.clone());
        tokio::spawn(async move { axum::serve(porta_tcp, rotas).await.unwrap() });
        Self { endereco, m }
    }

    /// Liga a cobrança no painel, com a chave e o segredo daqui.
    pub async fn guarda(&self, b: &Banca) {
        let segredos = json!({ "chave": CHAVE, "aviso": SEGREDO }).to_string();
        let fechado = b.app.cofre().unwrap().fecha("provedor/cobranca", segredos.as_bytes()).unwrap();
        sqlx::query(
            "insert into plataforma_provedores (id, ligado, campos, segredo, final) values ('cobranca', true, $1, $2, 'tira') \
             on conflict (id) do update set ligado = true, campos = excluded.campos, segredo = excluded.segredo",
        )
        .bind(json!({ "endereco": self.endereco }))
        .bind(fechado)
        .execute(&b.dono)
        .await
        .unwrap();
        // O endereço dos avisos já cadastrado lá, com tudo marcado.
        let url = format!(
            "http://abrir.{}:{}/chega/cobranca/stripe",
            b.app.config.dominio_base, b.app.config.porta
        );
        self.avisa_em(&[json!({ "url": url, "status": "enabled", "enabled_events": ["*"] })]);
    }

    /// O endereço dos avisos como a pessoa cadastrou lá.
    pub fn avisa_em(&self, avisos: &[Value]) {
        self.m().avisos = avisos.to_vec();
    }
    pub fn portal_cancela(&self, como: Option<&'static str>) {
        self.m().cancela_no = como;
    }
    /// O cliente, do jeito que está lá.
    pub fn cliente(&self, id: &str) -> Value {
        self.m().uma(id).clone()
    }

    fn m(&self) -> MutexGuard<'_, Mundo> {
        self.m.lock().unwrap()
    }

    // A pessoa, na página de pagamento e no portal.

    /// Pagou com o cartão que termina em 4242. Devolve o número da assinatura.
    pub fn paga(&self, pagina: &str) -> String {
        self.m().conclui(pagina, false)
    }
    /// Escolheu boleto e ainda não pagou: assinatura `active`, fatura aberta. Depois, `paga_o_atraso`.
    pub fn emite_boleto(&self, pagina: &str) -> String {
        self.m().conclui(pagina, true)
    }
    /// Deixou a página vencer.
    pub fn vence(&self, pagina: &str) {
        self.m().uma(pagina)["status"] = "expired".into();
    }
    pub fn paga_o_atraso(&self, assinatura: &str) {
        self.m().recebe(assinatura);
    }
    /// O botão do portal: vale até o fim do que está pago, e aí termina.
    pub fn cancela_no_fim(&self, assinatura: &str) {
        let mut m = self.m();
        let agora = m.agora;
        let s = m.uma(assinatura);
        s["cancel_at_period_end"] = true.into();
        s["cancel_at"] = s["items"]["data"][0]["current_period_end"].clone();
        s["canceled_at"] = agora.into();
    }
    pub fn cancela(&self, assinatura: &str) {
        self.m().encerra(assinatura);
    }

    // O tempo e o dinheiro.

    /// O teste acaba, ou o mês vira, e a cobrança acontece.
    pub fn avanca_mes(&self, assinatura: &str) {
        self.vira(assinatura);
        if self.assinatura(assinatura)["status"] != "canceled" {
            self.cobra(assinatura);
        }
    }
    /// O mês virou, e a fatura ainda é rascunho: no de verdade isto dura cerca de uma hora.
    pub fn vira(&self, assinatura: &str) {
        let mut m = self.m();
        let s = m.uma(assinatura).clone();
        assert!(["trialing", "active", "past_due"].contains(&s["status"].as_str().unwrap()), "{s}");
        let fim = s["items"]["data"][0]["current_period_end"].as_i64().unwrap();
        m.agora = fim;
        if s["cancel_at_period_end"] == true {
            m.encerra(assinatura);
            return;
        }
        let ancora =
            OffsetDateTime::from_unix_timestamp(s["billing_cycle_anchor"].as_i64().unwrap()).unwrap();
        let s = m.uma(assinatura);
        s["items"]["data"][0]["current_period_start"] = fim.into();
        s["items"]["data"][0]["current_period_end"] = mes_que_vem(fim, ancora.day()).into();
        if s["status"] == "trialing" {
            s["status"] = "active".into();
        }
        let valor = s["items"]["data"][0]["price"]["unit_amount"].as_i64().unwrap();
        m.fatura(assinatura, valor, "subscription_cycle");
    }
    pub fn cobra(&self, assinatura: &str) {
        self.m().cobra(assinatura);
    }
    pub fn falha_a_proxima(&self, assinatura: &str) {
        self.m().recusa.insert(assinatura.to_owned());
    }
    /// Devolve o dinheiro de uma fatura paga, inteiro.
    pub fn devolve(&self, fatura: &str) {
        let mut m = self.m();
        let c = m.cobranca_de(fatura);
        c["refunded"] = true.into();
        c["amount_refunded"] = c["amount"].clone();
    }
    /// Devolve só uma parte, no painel do fornecedor: a cobrança continua sem `refunded`.
    pub fn devolve_parte(&self, fatura: &str, quanto: i64) {
        let mut m = self.m();
        let c = m.cobranca_de(fatura);
        c["amount_refunded"] = (c["amount_refunded"].as_i64().unwrap_or(0) + quanto).into();
    }
    /// O dono do cartão reclamou no banco. `como` é a situação da contestação: `needs_response`, `lost`, `won`...
    pub fn contesta(&self, fatura: &str, como: &str) {
        let mut m = self.m();
        let id = m.id("du");
        let c = m.cobranca_de(fatura);
        c["disputed"] = true.into();
        let d = json!({ "id": id, "object": "dispute", "charge": c["id"], "payment_intent": c["payment_intent"],
            "amount": c["amount"], "currency": "brl", "reason": "general", "status": como });
        m.contestacoes.retain(|x| x["payment_intent"] != d["payment_intent"]);
        m.contestacoes.push(d);
    }

    // O que dá errado do lado de lá.

    /// A chave passou a ser de outra conta: nada do que existia existe nela.
    pub fn outra_conta(&self) {
        let mut m = self.m();
        m.coisas.clear();
        m.repetidos.clear();
    }
    /// O banco do cartão não aceita a devolução.
    pub fn recusa_devolver(&self, sim: bool) {
        self.m().recusa_devolver = sim;
    }
    pub fn fora_do_ar(&self, sim: bool) {
        self.m().fora_do_ar = sim;
    }
    pub fn sem_permissao(&self, sim: bool) {
        self.m().sem_permissao = sim;
    }
    /// A chave restrita que só não alcança estes.
    pub fn sem_permissao_em(&self, quais: &[&'static str]) {
        self.m().nega = quais.to_vec();
    }
    pub fn sem_portal(&self, sim: bool) {
        self.m().sem_portal = sim;
    }
    /// Os próximos `n` pedidos que criam ou mudam algo levam erro 500, e a chave de repetir guarda esse erro.
    pub fn tropeca(&self, n: u32) {
        self.m().tropeca = n;
    }

    /// A próxima troca de preço vale, mas a resposta se perde num erro deles.
    pub fn engole_a_proxima(&self) {
        self.m().engole = 1;
    }
    /// O mês de agora começou há tantos dias, e termina tantos dias antes.
    pub fn faz_tempo(&self, assinatura: &str, dias: i64) {
        let mut m = self.m();
        let volta = |v: &mut Value| *v = (v.as_i64().unwrap() - dias * DIA).into();
        let s = m.uma(assinatura);
        volta(&mut s["billing_cycle_anchor"]);
        volta(&mut s["items"]["data"][0]["current_period_start"]);
        volta(&mut s["items"]["data"][0]["current_period_end"]);
        for f in m.faturas.iter_mut().filter(|f| f["_assinatura"] == assinatura) {
            for l in f["lines"]["data"].as_array_mut().unwrap() {
                volta(&mut l["period"]["start"]);
                volta(&mut l["period"]["end"]);
            }
        }
    }

    // O que o teste olha.

    pub fn agora(&self) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(self.m().agora).unwrap()
    }
    pub fn chegou(&self) -> Vec<Chegou> {
        self.m().chegou.clone()
    }
    pub fn assinatura(&self, id: &str) -> Value {
        self.m().uma(id).clone()
    }
    /// Escreve direto na assinatura, para as situações que não têm botão.
    pub fn escreve(&self, id: &str, campo: &str, valor: Value) {
        self.m().uma(id)[campo] = valor;
    }
    /// As faturas da assinatura, da mais nova para a mais velha.
    pub fn faturas(&self, assinatura: &str) -> Vec<String> {
        let m = self.m();
        let l = m.faturas.iter().rev().filter(|f| f["_assinatura"] == assinatura);
        l.map(|f| f["id"].as_str().unwrap().to_owned()).collect()
    }

    /// Um aviso assinado agora, com o relógio de verdade. `de` é uma assinatura, uma página ou um cliente.
    pub fn aviso(&self, tipo: &str, de: &str) -> (Vec<u8>, String) {
        let (id, mut objeto) = {
            let mut m = self.m();
            (m.id("evt"), m.uma(de).clone())
        };
        sem_o_de_dentro(&mut objeto);
        let agora = OffsetDateTime::now_utc().unix_timestamp();
        let corpo =
            json!({ "id": id, "object": "event", "api_version": VERSAO, "created": agora, "livemode": false,
            "pending_webhooks": 1, "type": tipo, "data": { "object": objeto } })
            .to_string()
            .into_bytes();
        let c = assina(SEGREDO, &corpo, agora);
        (corpo, format!("t={agora},v1={c}"))
    }
}

/// O `v1` de um aviso: HMAC-SHA256 de `t.corpo`, em hexadecimal.
pub fn assina(segredo: &str, corpo: &[u8], t: i64) -> String {
    let mut m = Hmac::<sha2::Sha256>::new_from_slice(segredo.as_bytes()).unwrap();
    m.update(format!("{t}.").as_bytes());
    m.update(corpo);
    m.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect()
}
