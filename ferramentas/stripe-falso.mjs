// Um Stripe de mentira para ver a assinatura inteira no computador, sem conta e sem internet. Nada aqui cobra ninguém.
// Rodar: node ferramentas/stripe-falso.mjs
// No painel, em Cobrança: endereço http://127.0.0.1:4242, chave e segredo dos avisos como ele escreve ao ligar.
// PORTA (4242), AVISA (para onde vão os avisos, padrão http://abrir.localhost:8081/chega/cobranca/stripe; vazio não manda),
// SEGREDO (com que os avisos são assinados). Só escuta neste computador e esquece tudo ao fechar.
// Quem prova as regras é o irmão dele dos testes, servidor/crates/plataforma/tests/comum/stripe.rs: mudou um, veja o outro.
import dns from 'node:dns';
import { createHmac } from 'node:crypto';
import { createServer } from 'node:http';

// O Node não sabe, como o navegador sabe, que tudo que termina em .localhost é este computador.
const acha = dns.lookup;
dns.lookup = (nome, ...resto) => acha(nome.endsWith('.localhost') ? 'localhost' : nome, ...resto);

const PORTA = Number(process.env.PORTA ?? 4242);
const AVISA = process.env.AVISA ?? 'http://abrir.localhost:8081/chega/cobranca/stripe';
// Com o começo que o painel espera, montados aqui: escritos inteiros, pareceriam de verdade.
const SEGREDO = process.env.SEGREDO || ['whsec', 'de', 'mentira', '0000'].join('_');
const CHAVE = ['rk', 'test', 'mentira', '0000'].join('_');
const EU = `http://127.0.0.1:${PORTA}`;
const DIA = 86_400;

let n = 0, salto = 0;
const agora = () => Math.floor(Date.now() / 1000) + salto;
const novo = (p) => `${p}_mentira${Date.now().toString(36)}${String(++n).padStart(4, '0')}`;
const coisas = new Map(), faturas = [], pagamentos = [], repetidos = new Map(), recusa = new Set();

/** Cada assinatura tem o seu relógio: levar uma para o mês que vem não mexe nas outras. */
function noTempoDe(s, faz) {
  salto = s._salto ?? 0;
  try { return faz(); } finally { s._salto = salto; salto = 0; }
}

class Nao extends Error {
  constructor(status, codigo, param, type = 'invalid_request_error') {
    super(codigo);
    Object.assign(this, { status, corpo: { error: { type, code: codigo, param, message: 'Recusado pelo Stripe de mentira.' } } });
  }
}
const pega = (id, tipo) => {
  const v = coisas.get(id);
  if (!v || (tipo && v.object !== tipo)) throw new Nao(404, 'resource_missing', 'id');
  return v;
};
/** Produto arquivado não aceita preço novo, e a recusa vem sem código. */
const aVenda = (id, campo) => {
  const v = coisas.get(id);
  if (v?.object !== 'product') throw new Nao(400, 'resource_missing', campo);
  if (!v.active) throw new Nao(400, '', campo);
  return id;
};
const doTipo = (t) => [...coisas.values()].filter((v) => v.object === t).reverse();
const lista = (url, l, c) => ({ object: 'list', url, has_more: l.length > (c.limit ?? 10), data: l.slice(0, c.limit ?? 10) });
const mesQueVem = (t, dia) => {
  const d = new Date(t * 1000);
  const ultimo = new Date(Date.UTC(d.getUTCFullYear(), d.getUTCMonth() + 2, 0)).getUTCDate();
  d.setUTCDate(1);
  d.setUTCMonth(d.getUTCMonth() + 1);
  d.setUTCDate(Math.min(dia, ultimo));
  return d.getTime() / 1000;
};
const diaDe = (t) => new Date(t * 1000).getUTCDate();
/** O que começa com `_` é daqui e não sai. */
const limpo = (v) => JSON.stringify(v, (k, x) => (k.startsWith('_') ? undefined : x));

function expande(v, [k, ...resto]) {
  if (Array.isArray(v)) return v.map((x) => expande(x, [k, ...resto]));
  if (!k || v === null || typeof v !== 'object') return v;
  let dentro = k === 'payments' ? v._payments : v[k];
  if (typeof dentro === 'string') dentro = coisas.get(dentro) ?? pagamentos.map((p) => p._cobranca).find((x) => x.id === dentro) ?? dentro;
  return { ...v, [k]: expande(dentro, resto) };
}

// O dinheiro.

function fatura(s, valor, motivo) {
  const i = s.items.data[0], id = novo('in'), pi = novo('pi');
  const f = {
    id, object: 'invoice', status: 'draft', billing_reason: motivo, created: agora(), customer: s.customer, currency: 'brl', amount_due: valor, amount_paid: 0,
    amount_remaining: valor, total: valor, attempted: false, attempt_count: 0, next_payment_attempt: null, hosted_invoice_url: null, period_start: agora(), period_end: agora(),
    status_transitions: { finalized_at: null, marked_uncollectible_at: null, paid_at: null, voided_at: null },
    parent: { type: 'subscription_details', subscription_details: { subscription: s.id, metadata: {} } },
    lines: { object: 'list', has_more: false, data: [{
      id: novo('il'), object: 'line_item', amount: valor, currency: 'brl', quantity: 1, period: { start: i.current_period_start, end: i.current_period_end },
      parent: { type: 'subscription_item_details', subscription_item_details: { subscription: s.id, subscription_item: i.id, proration: false } },
    }] },
    _de: s.id, _pi: pi,
    _payments: { object: 'list', has_more: false, data: valor ? [{ id: novo('inpay'), object: 'invoice_payment', invoice: id, amount_requested: valor, amount_paid: null, is_default: true, status: 'open', payment: { type: 'payment_intent', payment_intent: pi } }] : [] },
  };
  faturas.unshift(f);
  s.latest_invoice = id;
  return f;
}

/** Uma troca no meio do mês: devolve o que sobra do preço de antes e cobra o mesmo pedaço do novo. */
function acerto(i, valor, em) {
  const [de, ate] = [i.current_period_start, i.current_period_end];
  // Aqui cada assinatura tem o seu relógio: a de meses à frente faz a conta no começo do mês dela.
  const t = Math.min(Math.max(em, de), ate - 1);
  const linha = (v) => ({
    id: novo('il'), object: 'line_item', amount: v, currency: 'brl', quantity: 1, period: { start: t, end: ate },
    parent: { type: 'subscription_item_details', subscription_item_details: { subscription_item: i.id, proration: true } },
  });
  const pedaco = (v) => Math.round((v * (ate - t)) / (ate - de));
  return [linha(-pedaco(i.price.unit_amount)), linha(pedaco(valor))];
}

function recebe(s) {
  for (const f of faturas.filter((x) => x._de === s.id && x.status === 'open')) {
    Object.assign(f, { status: 'paid', amount_paid: f.amount_due, amount_remaining: 0, next_payment_attempt: null });
    f.status_transitions.paid_at = agora();
    for (const p of f._payments.data) Object.assign(p, { status: 'paid', amount_paid: f.amount_due });
    const p = pagamentos.find((x) => x.id === f._pi);
    if (p) { p.status = 'succeeded'; Object.assign(p._cobranca, { status: 'succeeded', paid: true }); }
    avisa('invoice.paid', f);
  }
  s.status = 'active';
}

function cobra(s, f) {
  Object.assign(f, { status: 'open', hosted_invoice_url: `${EU}/recibo/${f.id}` });
  f.status_transitions.finalized_at = agora();
  if (!f.total) {
    f.status = 'paid';
    f.status_transitions.paid_at = agora();
    return;
  }
  const ch = novo('ch');
  Object.assign(f, { attempted: true, attempt_count: 1 });
  pagamentos.unshift({
    id: f._pi, object: 'payment_intent', amount: f.total, currency: 'brl', created: agora(), customer: s.customer, latest_charge: ch, status: 'requires_payment_method',
    _cobranca: { id: ch, object: 'charge', amount: f.total, amount_refunded: 0, currency: 'brl', customer: s.customer, disputed: false, refunded: false, paid: false, payment_intent: f._pi, status: 'failed' },
  });
  if (!recusa.delete(s.id)) return recebe(s);
  f.next_payment_attempt = agora() + 3 * DIA;
  s.status = 'past_due';
  avisa('invoice.payment_failed', f);
}

function encerra(s) {
  Object.assign(s, { status: 'canceled', ended_at: agora(), canceled_at: s.canceled_at ?? agora() });
  for (const f of faturas) if (f._de === s.id) f.next_payment_attempt = null;
  avisa('customer.subscription.deleted', s);
}

function assina(p) {
  const ancora = Math.max(p._teste ?? 0, agora()), testa = ancora > agora();
  const pm = novo('pm'), id = novo('sub');
  // O que a página cria nasce arquivado, e não aceita outro preço.
  const produto = novo('prod');
  coisas.set(produto, { id: produto, object: 'product', active: false, name: p._plano, created: agora() });
  coisas.set(pm, { id: pm, object: 'payment_method', type: 'card', card: { brand: 'visa', last4: '4242' } });
  const s = {
    id, object: 'subscription', status: testa ? 'trialing' : 'active', billing_cycle_anchor: ancora, created: agora(), start_date: agora(), currency: 'brl', customer: p.customer,
    default_payment_method: pm, default_source: null, cancel_at: null, cancel_at_period_end: false, canceled_at: null, ended_at: null, collection_method: 'charge_automatically',
    latest_invoice: null, livemode: false, pause_collection: null, metadata: {}, trial_start: testa ? agora() : null, trial_end: testa ? ancora : null, _plano: p._plano,
    items: { object: 'list', has_more: false, data: [{
      id: novo('si'), object: 'subscription_item', quantity: 1, subscription: id, current_period_start: agora(), current_period_end: testa ? ancora : mesQueVem(ancora, diaDe(ancora)),
      price: { id: novo('price'), object: 'price', active: true, currency: 'brl', product: produto, type: 'recurring', unit_amount: p._valor, recurring: { interval: 'month', interval_count: 1, usage_type: 'licensed' } },
    }] },
  };
  coisas.set(id, s);
  cobra(s, fatura(s, testa ? 0 : p._valor, 'subscription_create'));
  Object.assign(p, { status: 'complete', payment_status: 'paid', subscription: id, url: null });
  avisa('customer.subscription.created', s);
  avisa('checkout.session.completed', p);
}

/** O relógio desta assinatura pula para a próxima cobrança dela. */
function vira(s) {
  const i = s.items.data[0];
  salto += Math.max(0, i.current_period_end - agora());
  if (s.cancel_at_period_end) return encerra(s);
  i.current_period_start = i.current_period_end;
  i.current_period_end = mesQueVem(i.current_period_end, diaDe(s.billing_cycle_anchor));
  if (s.status === 'trialing') s.status = 'active';
  cobra(s, fatura(s, i.price.unit_amount, 'subscription_cycle'));
  avisa('customer.subscription.updated', s);
}

// Os avisos.

let fila = Promise.resolve();
function avisa(type, objeto) {
  if (!AVISA) return;
  const corpo = `{"id":"${novo('evt')}","object":"event","api_version":"2026-12-16.endive","created":${agora()},"livemode":false,"type":"${type}","data":{"object":${limpo(objeto)}}}`;
  fila = fila.then(async () => {
    // A hora da assinatura é a de verdade: quem recebe confere com o relógio dele.
    const t = Math.floor(Date.now() / 1000);
    const v1 = createHmac('sha256', SEGREDO).update(`${t}.${corpo}`).digest('hex');
    const r = await fetch(AVISA, { method: 'POST', headers: { 'content-type': 'application/json', 'stripe-signature': `t=${t},v1=${v1}` }, body: corpo, signal: AbortSignal.timeout(5000) }).then((x) => x.status, (e) => e.cause?.code ?? e.name);
    console.log(`aviso ${type}: ${r}`);
  });
}

// O que a Silvea pede.

const PEDIDOS = {
  'POST customers': (_, c) => {
    const id = novo('cus');
    coisas.set(id, { id, object: 'customer', created: agora(), name: c.name ?? null, email: c.email ?? null, default_source: null, livemode: false, invoice_settings: { default_payment_method: null } });
    return coisas.get(id);
  },
  'POST checkout/sessions': (_, c) => {
    if ('payment_method_types[0]' in c) throw new Nao(400, 'parameter_unknown', 'payment_method_types');
    const linha = (k) => c[`line_items[0]${k}`];
    for (const k of ['[quantity]', '[price_data][currency]', '[price_data][unit_amount]', '[price_data][recurring][interval]', '[price_data][product_data][name]']) if (!linha(k)) throw new Nao(400, 'parameter_missing', `line_items[0]${k}`);
    if (c.mode !== 'subscription' || !c.success_url) throw new Nao(400, 'parameter_missing', 'mode');
    pega(c.customer, 'customer');
    if ((c['custom_text[submit][message]'] ?? '').length > 1200) throw new Nao(400, 'parameter_invalid_string_too_long', 'custom_text[submit][message]');
    const teste = c['subscription_data[trial_end]'] ? Number(c['subscription_data[trial_end]']) : null;
    if (teste && teste < agora() + 2 * DIA) throw new Nao(400, '', 'subscription_data[trial_end]');
    const id = novo('cs');
    coisas.set(id, {
      id, object: 'checkout.session', mode: 'subscription', status: 'open', payment_status: 'unpaid', customer: c.customer, subscription: null, created: agora(), expires_at: Number(c.expires_at ?? agora() + DIA),
      client_reference_id: c.client_reference_id ?? null, locale: c.locale ?? null, success_url: c.success_url, cancel_url: c.cancel_url ?? null, livemode: false, payment_method_types: ['card'], url: `${EU}/pagar/${id}`,
      _valor: Number(linha('[price_data][unit_amount]')), _teste: teste, _plano: linha('[price_data][product_data][name]'), _diz: c['custom_text[submit][message]'] ?? '',
    });
    return coisas.get(id);
  },
  'GET checkout/sessions/:': ([id]) => vence(pega(id, 'checkout.session')),
  'POST checkout/sessions/:/expire': ([id]) => {
    const p = vence(pega(id, 'checkout.session'));
    if (p.status !== 'open') throw new Nao(400, '', 'session');
    return Object.assign(p, { status: 'expired', url: null });
  },
  'GET subscriptions/:': ([id]) => pega(id, 'subscription'),
  'POST subscriptions/:': ([id], c) => {
    const s = pega(id, 'subscription'), i = s.items.data[0], novo_ = Number(c['items[0][price_data][unit_amount]']);
    if (s.status === 'canceled' || c['items[0][id]'] !== i.id) throw new Nao(400, 'resource_missing', 'items[0][id]');
    const produto = aVenda(c['items[0][price_data][product]'], 'items[0][price_data][product]');
    if (c.proration_behavior === 'always_invoice') noTempoDe(s, () => {
      const linhas = acerto(i, novo_, Number(c.proration_date));
      if (c.payment_behavior === 'error_if_incomplete' && recusa.delete(s.id)) throw new Nao(402, 'card_declined', '', 'card_error');
      const f = fatura(s, linhas.reduce((t, l) => t + l.amount, 0), 'subscription_update');
      f.lines.data = linhas;
      cobra(s, f);
    });
    i.price = { ...i.price, id: novo('price'), product: produto, unit_amount: novo_ };
    s._plano = coisas.get(produto)?.name ?? s._plano;
    if ('metadata[mudanca]' in c) s.metadata = { ...s.metadata, mudanca: c['metadata[mudanca]'] };
    avisa('customer.subscription.updated', s);
    return s;
  },
  'POST products': (_, c) => {
    if (!c.name) throw new Nao(400, 'parameter_missing', 'name');
    const id = novo('prod');
    coisas.set(id, { id, object: 'product', active: true, name: c.name, created: agora() });
    return coisas.get(id);
  },
  'GET products/:': ([id]) => pega(id, 'product'),
  'GET products': (_, c, u) => lista(u, doTipo('product'), c),
  'POST invoices/create_preview': (_, c) => {
    const s = pega(c.subscription, 'subscription'), k = 'subscription_details', valor = Number(c[`${k}[items][0][price_data][unit_amount]`]);
    aVenda(c[`${k}[items][0][price_data][product]`], `${k}[items][0][price_data][product]`);
    const linhas = acerto(s.items.data[0], valor, Number(c[`${k}[proration_date]`]));
    // A próxima mensalidade vem junto na prévia, e não é o que se cobra agora.
    linhas.push({ id: novo('il'), object: 'line_item', amount: valor, currency: 'brl', parent: { type: 'subscription_item_details', subscription_item_details: { proration: false } } });
    return { id: novo('upcoming_in'), object: 'invoice', lines: { object: 'list', has_more: false, data: linhas } };
  },
  'DELETE subscriptions/:': ([id]) => {
    const s = pega(id, 'subscription');
    if (s.status === 'canceled') throw new Nao(404, 'resource_missing', 'id');
    noTempoDe(s, () => encerra(s));
    return s;
  },
  'GET customers': (_, c, u) => lista(u, doTipo('customer'), c),
  'GET checkout/sessions': (_, c, u) => lista(u, doTipo('checkout.session'), c),
  'GET subscriptions': (_, c, u) => lista(u, doTipo('subscription'), c),
  'GET invoices': (_, c, u) => lista(u, faturas.filter((f) => !c.subscription || f._de === c.subscription), c),
  'GET payment_intents': (_, c, u) => lista(u, pagamentos.filter((p) => !c.customer || p.customer === c.customer), c),
  'GET disputes': (_, c, u) => lista(u, [], c),
  'GET billing_portal/configurations': (_, c, u) => lista(u, [{ id: 'bpc_mentira', object: 'billing_portal.configuration', active: true, is_default: true }], c),
  'POST billing_portal/sessions': (_, c) => {
    pega(c.customer, 'customer');
    const id = novo('bps');
    coisas.set(id, { id, object: 'billing_portal.session', customer: c.customer, created: agora(), return_url: c.return_url ?? null, url: `${EU}/portal/${id}` });
    return coisas.get(id);
  },
};
function vence(p) {
  if (p.status === 'open' && p.expires_at <= agora()) Object.assign(p, { status: 'expired', url: null });
  return p;
}
function atende(metodo, caminho, c) {
  const partes = caminho.slice(4).split('/');
  for (const [k, f] of Object.entries(PEDIDOS)) {
    const [m, molde] = k.split(' '), l = molde.split('/');
    if (m === metodo && l.length === partes.length && l.every((x, i) => x === ':' || x === partes[i])) return f(partes.filter((_, i) => l[i] === ':'), c, caminho);
  }
  throw new Nao(404, '', '');
}

// As telas.

const seguro = (t) => String(t).replace(/[&<>"']/g, (x) => `&#${x.charCodeAt(0)};`);
const reais = (v) => (v / 100).toLocaleString('pt-BR', { style: 'currency', currency: 'BRL' });
const quando = (t) => new Date(t * 1000).toLocaleDateString('pt-BR', { timeZone: 'America/Sao_Paulo', day: 'numeric', month: 'long', year: 'numeric' });
const DITO = { trialing: 'Em teste', active: 'Em dia', past_due: 'Em atraso', canceled: 'Cancelada' };
const PAGA = { paid: 'paga', open: 'aberta' };
const botao = (faz, nome, forte = false) => `<form method="post" action="${faz}"><button${forte ? ' class="forte"' : ''}>${nome}</button></form>`;
const tela = (titulo, dentro) => `<!doctype html><html lang="pt-BR"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>${titulo}</title><style>
body{margin:0;font:16px/1.5 system-ui,sans-serif;color:#17181a;background:#f8f8f7}main{max-width:440px;margin:0 auto;padding:24px 16px}
.aviso{background:#a5430b;color:#fff;padding:12px 16px;text-align:center;font-weight:600}h1{font-size:22px;margin:8px 0}form{margin:8px 0}
button{width:100%;min-height:48px;font:inherit;border:1px solid #dcdcd9;border-radius:10px;background:#fff;cursor:pointer}.forte{background:#f9b52b;border-color:#f9b52b;font-weight:600}
button:focus-visible{outline:3px solid #17181a;outline-offset:2px}.valor{font-size:30px;font-weight:600;margin:0}p{margin:8px 0}</style>
<div class="aviso" role="note">Página de mentira. Ninguém é cobrado e nenhum cartão é pedido.</div><main>${dentro}</main></html>`;

function mostra(caminho) {
  const [, onde, id] = caminho.split('/');
  if (onde === 'pagar') {
    const p = vence(pega(id, 'checkout.session'));
    if (p.status !== 'open') return tela('Página fechada', `<h1>Esta página já fechou</h1><p>Volte para a Silvea e comece de novo.</p>`);
    const inicio = p._teste ? `A primeira cobrança seria em ${quando(p._teste)}.` : 'A primeira cobrança seria agora.';
    return tela('Pagamento de mentira', `<p>${seguro(p._plano)}</p><p class="valor">${reais(p._valor)} por mês</p><p>${inicio} O cartão de mentira termina em 4242.</p>${p._diz && `<p><b>${seguro(p._diz)}</b></p>`}${botao(`${caminho}/pagar`, 'Pagar', true)}${botao(`${caminho}/desistir`, 'Desistir')}`);
  }
  if (onde === 'portal') {
    const b = pega(id, 'billing_portal.session'), s = doTipo('subscription').find((x) => x.customer === b.customer);
    const volta = b.return_url ? `<p><a href="${seguro(b.return_url)}">Voltar para a Silvea</a></p>` : '';
    if (!s) return tela('Assinatura de mentira', `<h1>Nenhuma assinatura</h1>${volta}`);
    const i = s.items.data[0], vive = s.status !== 'canceled';
    const l = faturas.filter((f) => f._de === s.id && f.total).map((f) => `<li>${quando(f.lines.data[0].period.start)}: ${reais(f.total)}, ${PAGA[f.status]}</li>`).join('');
    const fala = !vive ? '' : s.cancel_at_period_end ? `<p>Termina em ${quando(i.current_period_end)}.</p>` : `<p>Próxima cobrança em ${quando(i.current_period_end)}.${recusa.has(s.id) ? ' Ela vai falhar.' : ''}</p>`;
    const faz = !vive ? '' : [
      s.status === 'past_due' && botao(`${caminho}/pagar`, 'Pagar o atraso', true),
      !recusa.has(s.id) && botao(`${caminho}/falhar`, 'Falhar a próxima'),
      botao(`${caminho}/virar`, 'Ir para o dia da próxima cobrança'),
      !s.cancel_at_period_end && botao(`${caminho}/cancelar`, 'Cancelar no fim do período'),
      botao(`${caminho}/cancelar-ja`, 'Cancelar agora'),
    ].filter(Boolean).join('');
    return tela('Assinatura de mentira', `<h1>${seguro(s._plano)}</h1><p>${reais(i.price.unit_amount)} por mês. ${DITO[s.status]}.</p>${fala}${faz}${l && `<h1>Cobranças</h1><ul>${l}</ul>`}${volta}`);
  }
  const f = onde === 'recibo' && faturas.find((x) => x.id === id);
  if (!f) throw new Nao(404, '', '');
  return tela('Recibo de mentira', `<h1>Recibo</h1><p class="valor">${reais(f.total)}</p><p>De ${quando(f.lines.data[0].period.start)} a ${quando(f.lines.data[0].period.end)}. Está ${PAGA[f.status]}.</p>`);
}

/** O botão que a pessoa tocou. Devolve para onde ela vai. */
function toca(caminho) {
  const [, onde, id, faz] = caminho.split('/');
  if (onde === 'pagar') {
    const p = vence(pega(id, 'checkout.session'));
    if (p.status !== 'open') return `/pagar/${id}`;
    if (faz === 'desistir') return p.cancel_url ?? `/pagar/${id}`;
    if (faz !== 'pagar') throw new Nao(404, '', '');
    assina(p);
    return p.success_url;
  }
  if (onde !== 'portal') throw new Nao(404, '', '');
  const b = pega(id, 'billing_portal.session'), s = doTipo('subscription').find((x) => x.customer === b.customer);
  if (s && s.status !== 'canceled') noTempoDe(s, () => {
    if (faz === 'falhar') recusa.add(s.id);
    else if (faz === 'virar') vira(s);
    else if (faz === 'cancelar-ja') encerra(s);
    else {
      if (faz === 'pagar') recebe(s);
      else if (faz === 'cancelar') Object.assign(s, { cancel_at_period_end: true, cancel_at: s.items.data[0].current_period_end, canceled_at: agora() });
      else throw new Nao(404, '', '');
      avisa('customer.subscription.updated', s);
    }
  });
  return `/portal/${id}`;
}

const servidor = createServer(async (req, res) => {
  const u = new URL(req.url, EU);
  const manda = (status, tipo, corpo, mais) => res.writeHead(status, { 'content-type': `${tipo}; charset=utf-8`, 'cache-control': 'no-store', ...mais }).end(corpo);
  let corpo = '';
  for await (const p of req) if ((corpo += p).length > 1e5) return req.destroy();
  try {
    if (!u.pathname.startsWith('/v1/')) {
      if (req.method === 'POST') return manda(303, 'text/plain', '', { location: toca(u.pathname) });
      return manda(200, 'text/html', mostra(u.pathname));
    }
    if (!/^Bearer \S/.test(req.headers.authorization ?? '')) throw new Nao(401, '', '');
    const bruto = req.method === 'POST' ? corpo : u.search.slice(1);
    const c = Object.fromEntries(new URLSearchParams(bruto));
    const chave = req.method === 'POST' && req.headers['idempotency-key'], pedido = `${u.pathname} ${bruto}`;
    const antes = chave && repetidos.get(chave);
    if (antes && antes.pedido !== pedido) throw new Nao(400, '', '', 'idempotency_error');
    if (antes) return manda(antes.status, 'application/json', antes.r);
    let v;
    try { v = atende(req.method, u.pathname, c); } catch (e) {
      // O de verdade guarda a recusa também. Só não guarda o pedido que nem começou: campo que falta ou que ele não conhece.
      if (chave && e instanceof Nao && !e.corpo.error.code.startsWith('parameter_')) repetidos.set(chave, { pedido, status: e.status, r: JSON.stringify(e.corpo) });
      throw e;
    }
    for (const k of Object.keys(c)) if (k.startsWith('expand[')) v = expande(v, c[k].split('.'));
    const r = limpo(v);
    if (chave) repetidos.set(chave, { pedido, status: 200, r });
    manda(200, 'application/json', r);
  } catch (e) {
    if (!(e instanceof Nao)) console.error(e);
    if (u.pathname.startsWith('/v1/')) return manda(e.status ?? 500, 'application/json', JSON.stringify(e.corpo ?? { error: { type: 'api_error' } }));
    manda(e.status ?? 500, 'text/html', tela('Não achei', '<h1>Esta página não existe</h1><p>Se o Stripe de mentira foi ligado de novo, ele esqueceu tudo. Comece pela Silvea.</p>'));
  }
});
servidor.listen(PORTA, '127.0.0.1', () => {
  console.log(`Stripe de mentira em ${EU}. Nada aqui cobra ninguém.`);
  console.log(`No painel: endereço ${EU}, chave ${CHAVE}, segredo dos avisos ${SEGREDO}`);
  console.log(AVISA ? `Avisos para ${AVISA}` : 'Sem mandar avisos.');
});
