/**
 * O robô anda no sistema como cada cargo e aponta o que está torto. Não entra na CI: leva alguns minutos.
 *
 *   node ferramentas/robo.js                          tudo
 *   node ferramentas/robo.js --quem=bia,plataforma    só essas pessoas
 *   node ferramentas/robo.js --telas=agenda,caixa     só essas telas
 *   node ferramentas/robo.js --so=telas | --so=teclado
 *   node ferramentas/robo.js --porta=8098             outro banco e outra porta: dá para andar em paralelo
 *   node ferramentas/robo.js --escura                a mesma volta com a tela escura, com o contraste medido
 *   node ferramentas/robo.js --fotos=/tmp/fotos       guarda uma foto de cada tela com problema
 *
 * Cria um banco só dele, liga um servidor só dele e desfaz os dois no fim. Nunca aceita um endereço de fora: ele clica
 * em tudo. Precisa do Postgres no ar, de `cargo build -p silvea` e de `npm run build` em `web/`.
 * PROGRAMA e POSTGRES trocam onde achar o programa e o banco. Sai com 1 se achar erro.
 */
const { spawn, spawnSync } = require('node:child_process');
const { createHmac, randomBytes } = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');
const { chromium } = require('playwright');

const RAIZ = path.join(__dirname, '..');
const opcao = (n) => process.argv.find((a) => a.startsWith(`--${n}=`))?.slice(n.length + 3);
const lista = (n) => opcao(n)?.split(',').filter(Boolean);
const PORTA = Number(opcao('porta') ?? 8099);
const BANCO = PORTA === 8099 ? 'silvea_robo' : `silvea_robo_${PORTA}`;
const ESCURA = process.argv.includes('--escura');
const POSTGRES = process.env.POSTGRES ?? 'postgres://silvea_admin:dev@localhost';
const PROGRAMA = process.env.PROGRAMA ?? path.join(process.env.CARGO_TARGET_DIR ?? path.join(RAIZ, 'servidor/target'), 'debug/silvea');
if (!/@(localhost|127\.0\.0\.1)(:\d+)?$/.test(POSTGRES)) throw new Error('O robô só mexe em Postgres desta máquina.');

const GENTE = [
  { quem: 'marina', casa: 'lumiar' }, { quem: 'paula', casa: 'lumiar' }, { quem: 'bia', casa: 'lumiar' },
  { quem: 'nico', casa: 'lumiar' }, { quem: 'sofia', casa: 'lumiar' },
  { quem: 'taina', casa: 'aroeira' }, { quem: 'iris', casa: 'aroeira' }, { quem: 'gil', casa: 'aroeira' }, { quem: 'gerencia', casa: 'aroeira' },
  { quem: 'lia', casa: 'horta' }, { quem: 'inara', casa: 'ipe' },
  { quem: 'yara', casa: 'quintal' }, { quem: 'celia', casa: 'quintal' },
  { quem: 'caetano', casa: 'vertice' }, { quem: 'nara', casa: 'vertice' }, { quem: 'dora', casa: 'vertice' }, { quem: 'berta', casa: 'vertice' },
  { quem: 'noemi', casa: 'alva' }, { quem: 'rita', casa: 'alva' },
  { quem: 'plataforma', casa: 'painel' },
].filter((g) => !lista('quem') || lista('quem').includes(g.quem));
/** O mouse e o dedo têm medidas diferentes. A janela encolhe sem recarregar, como quem vira o aparelho. */
const MAOS = [{ dedo: false, larguras: [1440, 1024] }, { dedo: true, larguras: [768, 390, 320] }];
const ALTURA = { 1440: 960, 1024: 768, 768: 1024, 390: 844, 320: 640 };
/** O que muda dado ou sai da tela não é pop-out: fica para gente. */
const NAO_TOCA = /\b(sair|apagar|excluir|descartar|remover|desfazer|encerrar|finalizar|assinar|imprimir|baixar|desligar|recarregar|tela cheia|falar|ditar|gravar)\b/i;
const POPS = 14;

const gasto = {};
const crono = async (n, f) => { const t = Date.now(); try { return await f(); } finally { gasto[n] = (gasto[n] ?? 0) + Date.now() - t; } };
const achados = new Map();
function anota(tela, tipo, onde, detalhe, quem, largura) {
  const k = `${tela}|${tipo}|${onde}`;
  const a = achados.get(k) ?? { tela, tipo, onde, detalhe, quem: new Set(), larguras: new Set(), vezes: 0 };
  a.quem.add(quem);
  a.larguras.add(largura);
  a.vezes++;
  achados.set(k, a);
}

/* Corre dentro da página: olha o que está à vista e devolve o que está torto. */
function olha({ dedo, dentro }) {
  const raiz = (dentro && [...document.querySelectorAll('dialog[open]')].at(-1)) || document.body;
  const saida = [];
  // Cor no meio do caminho não é a cor da tela.
  for (const m of document.getAnimations()) try { m.finish(); } catch { /* sem fim */ }
  const curto = (t) => (t ?? '').replace(/\s+/g, ' ').trim().slice(0, 42);
  const classe = (e) => (typeof e.className === 'string' ? e.className : e.getAttribute('class') ?? '').split(/\s+/).filter((c) => c && !c.startsWith('svelte-')).slice(0, 3).join('.');
  const nomeDe = (e) => {
    const pai = e.parentElement?.closest('[class]');
    return `${pai ? `${pai.tagName.toLowerCase()}.${classe(pai)} > ` : ''}${e.tagName.toLowerCase()}${classe(e) ? `.${classe(e)}` : ''}`;
  };
  const poe = (tipo, e, detalhe) => saida.push({ tipo, onde: nomeDe(e), detalhe, moldura: !dentro && !e.closest('main, dialog') });

  const vista = new Map();
  const seVe = (e) => {
    if (vista.has(e)) return vista.get(e);
    const s = getComputedStyle(e);
    const pai = e.parentElement;
    const v = s.visibility !== 'hidden' && s.display !== 'none' && Number(s.opacity) > 0.02 && !e.closest('[inert], .so-leitor') && (!pai || pai === document.documentElement || seVe(pai));
    vista.set(e, v);
    return v;
  };
  const caixa = (e) => e.getBoundingClientRect();

  /* Largura */
  for (const e of [document.documentElement, document.querySelector('main'), ...raiz.querySelectorAll('.carta-pop, .carta-pop > .miolo')]) {
    if (!e || !e.clientWidth || e.scrollWidth <= e.clientWidth + 1) continue;
    if (e !== document.documentElement && getComputedStyle(e).overflowX === 'visible') continue;
    const limite = caixa(e).left + e.clientWidth;
    const culpado = [...e.querySelectorAll('*')].filter((x) => {
      if (caixa(x).right <= limite + 1 || !caixa(x).width || getComputedStyle(x).position === 'fixed') return false;
      for (let p = x.parentElement; p && p !== e; p = p.parentElement) if (getComputedStyle(p).overflowX !== 'visible') return false;
      return true;
    })[0];
    saida.push({ tipo: 'rola de lado', onde: nomeDe(e), detalhe: `${e.scrollWidth - e.clientWidth} px${culpado ? `, por ${nomeDe(culpado)}` : ''}` });
  }

  /* Nome e alvo */
  const texto = (n) => {
    if (n.nodeType === 3) return n.data;
    if (n.nodeType !== 1 || n.getAttribute('aria-hidden') === 'true') return '';
    if (n.tagName === 'IMG') return n.alt;
    if (n.tagName !== 'svg' && getComputedStyle(n).display === 'none') return '';
    return n.getAttribute('aria-label') ?? (n.tagName === 'svg' ? n.querySelector('title')?.textContent ?? '' : [...n.childNodes].map(texto).join(' '));
  };
  const chama = (e) => {
    const por = e.getAttribute('aria-labelledby')?.split(/\s+/).map((i) => document.getElementById(i)?.textContent ?? '').join(' ');
    const campo = /^(INPUT|TEXTAREA|SELECT)$/.test(e.tagName);
    return curto(por || e.getAttribute('aria-label') || [...(e.labels ?? [])].map(texto).join(' ') || (campo ? '' : texto(e)) || e.title || (e.type === 'submit' ? e.value : ''));
  };
  const TOCA = 'button, a[href], input:not([type=hidden]), textarea, select, summary, [role=button], [role=checkbox], [role=switch], [role=tab], [role=radio], [role=option], [role=slider], [contenteditable=true]';
  const alvo = dedo ? 44 : 34;
  for (const e of raiz.querySelectorAll(TOCA)) {
    if (!seVe(e)) continue;
    const r = caixa(e);
    if (!r.width || !r.height) continue;
    const nome = e.matches("[aria-hidden=true] *") ? "." : chama(e);
    if (!nome) poe('sem nome', e, curto(e.placeholder || e.outerHTML));
    // Escondido do leitor de tela é atalho repetido: o controle de verdade está ao lado.
    if (e.disabled || e.matches('.pula, [aria-hidden=true] *')) continue;
    const s = getComputedStyle(e);
    // Palavra tocável no meio da frase cresce com a letra, não com o dedo.
    if (e.matches('.trecho, .lacuna *')) continue;
    if (s.display === 'inline' && [...(e.parentElement?.childNodes ?? [])].some((n) => n !== e && curto(n.textContent))) continue;
    let [w, h] = [r.width, r.height];
    const cobre = (x) => { const q = caixa(x); w = Math.max(w, q.width); h = Math.max(h, q.height); };
    for (const l of e.labels ?? []) cobre(l);
    for (const p of ['::before', '::after']) {
      const q = getComputedStyle(e, p);
      if (q.content !== 'none' && q.position === 'absolute' && q.pointerEvents !== 'none') { w = Math.max(w, parseFloat(q.width) || 0); h = Math.max(h, parseFloat(q.height) || 0); }
    }
    // A linha inteira se toca: o nome dentro dela é só o endereço.
    for (let p = e.parentElement; p && p !== raiz && /^(TD|TR|LI|DIV|SPAN|P|LABEL)$/.test(p.tagName); p = p.parentElement) if (getComputedStyle(p).cursor === 'pointer') cobre(p);
    // Coluna de gráfico e dente no mapa: trinta e um dias numa tira não chegam a 44 de largura, e a altura compensa.
    if (h >= 66 && (w >= 22 || e.closest('.dias'))) w = Math.max(w, alvo);
    // Na agenda a altura é a duração: uma consulta de 20 minutos não pode parecer de 40.
    const minimo = e.closest('.lugar, .leito') ? 18 : alvo;
    // Sete dias lado a lado não chegam a 44 num celular de 320.
    if (e.closest('.mes, .semana')) w = Math.max(w, innerWidth < 360 ? alvo : 0);
    if (w < minimo - 0.6 || h < minimo - 0.6) poe('alvo pequeno', e, `${Math.round(w)}x${Math.round(h)}, ${nome}`);
  }

  /* Cor */
  const tela = (window.__robo ??= Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d', { willReadFrequently: true }));
  const cores = (window.__cores ??= new Map());
  const cor = (c) => {
    if (cores.has(c)) return cores.get(c);
    tela.clearRect(0, 0, 1, 1);
    tela.fillStyle = c;
    tela.fillRect(0, 0, 1, 1);
    const d = tela.getImageData(0, 0, 1, 1).data;
    const v = [d[0], d[1], d[2], d[3] / 255];
    cores.set(c, v);
    return v;
  };
  const sobre = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3])).concat(1);
  const luz = (c) => { const [r, g, b] = c.map((v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
  const razao = (a, b) => { const [x, y] = [luz(a), luz(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
  const fundo = (e, x, y) => {
    const pilha = [];
    const pontos = document.elementsFromPoint(x, y);
    const i = pontos.indexOf(e);
    const camadas = i >= 0 ? pontos.slice(i) : (() => { const l = []; for (let p = e; p; p = p.parentElement) l.push(p); return l; })();
    for (const c of camadas) {
      const s = getComputedStyle(c);
      // Foto e degradê não têm uma cor só: ficam para o olho.
      if (/url|gradient/.test(s.backgroundImage) || /^(CANVAS|VIDEO|IMG)$/.test(c.tagName)) return null;
      let a = cor(s.backgroundColor);
      if (!a[3]) continue;
      for (let p = c; p; p = p.parentElement) { const o = Number(getComputedStyle(p).opacity); if (o < 1) a = [a[0], a[1], a[2], a[3] * o]; }
      pilha.push(a);
      if (a[3] > 0.995) break;
    }
    return pilha.reverse().reduce((b, a) => sobre(a, b), [255, 255, 255, 1]);
  };
  const mede = (e, tinta, x, y, detalhe) => {
    if (e.closest(':disabled, [aria-disabled=true], [aria-hidden=true]')) return;
    const f = fundo(e, x, y);
    if (!f) return;
    let t = cor(tinta);
    let o = 1;
    for (let p = e; p; p = p.parentElement) o *= Number(getComputedStyle(p).opacity);
    t = [t[0], t[1], t[2], t[3] * o];
    if (!t[3]) return;
    const r = razao(sobre(t, f), f);
    if (r < 4.45) poe('pouco contraste', e, `${r.toFixed(2)}, ${detalhe}`);
  };

  /* Texto: contraste e corte */
  const anda = document.createTreeWalker(raiz, NodeFilter.SHOW_TEXT);
  const faixa = document.createRange();
  for (let n = anda.nextNode(); n; n = anda.nextNode()) {
    if (!n.data.trim()) continue;
    const e = n.parentElement;
    if (/^(SCRIPT|STYLE|OPTION|TITLE)$/.test(e.tagName) || !seVe(e)) continue;
    faixa.selectNodeContents(n);
    const r = faixa.getBoundingClientRect();
    if (!r.width || !r.height) continue;
    const escreve = curto(n.data);
    const s = getComputedStyle(e);
    if (!/[\p{L}\p{N}]/u.test(n.data)) continue;
    mede(e, e instanceof SVGElement ? s.fill : s.color, r.left + r.width / 2, r.top + r.height / 2, escreve);
    if (e.closest('[aria-hidden=true]')) continue;
    // Quem corta: o primeiro de cima que esconde o que passa. Quem rola deixa ler o resto.
    for (let p = e; p && p !== document.documentElement; p = p.parentElement) {
      const q = getComputedStyle(p);
      if (q.position === 'fixed' && p !== e) break;
      if (/auto|scroll/.test(q.overflowX + q.overflowY) && p !== e) break;
      // Linhas contadas ou reticências: o corte é de propósito e se vê.
      if (q.overflowY === 'hidden' && q.webkitLineClamp && q.webkitLineClamp !== 'none') break;
      const b = caixa(p);
      const x = /hidden|clip/.test(q.overflowX);
      const y = /hidden|clip/.test(q.overflowY);
      if (x && r.right > b.right + 1.5 && r.left < b.right && r.right > b.left) {
        const pontos = q.textOverflow === 'ellipsis' || (q.webkitLineClamp && q.webkitLineClamp !== 'none');
        if (!pontos) poe('texto cortado', e, `${escreve}, por ${nomeDe(p)}`);
        break;
      }
      if (y && r.bottom > b.bottom + 3 && r.top < b.bottom - 3 && !(q.webkitLineClamp && q.webkitLineClamp !== 'none')) { poe('texto cortado', e, `${escreve}, embaixo, por ${nomeDe(p)}`); break; }
      if (x && q.textOverflow === 'ellipsis') break;
    }
  }
  for (const e of raiz.querySelectorAll('input[placeholder], textarea[placeholder]')) {
    if (!e.placeholder.trim() || e.value || !seVe(e)) continue;
    const r = caixa(e);
    if (r.width) mede(e, getComputedStyle(e, '::placeholder').color, r.left + r.width / 2, r.top + Math.min(20, r.height / 2), e.placeholder);
  }
  return saida;
}

/** O que está aberto por cima da tela, se houver. */
const quantosAbertos = (p) => p.evaluate(() => document.querySelectorAll('dialog[open]').length);

class Aba {
  constructor(p, pessoa) {
    Object.assign(this, { p, pessoa, tela: 'entrada', largura: 0 });
    p.on('requestfailed', (q) => {
      if (!/ABORTED/.test(q.failure()?.errorText ?? '')) this.anota('pedido falhou', this.rota(q.url()), q.failure()?.errorText);
    });
    p.on('response', (r) => r.status() >= 400 && this.anota(`resposta ${r.status()}`, `${r.request().method()} ${this.rota(r.url())}`, ''));
    // O navegador repete no console a resposta que já anotamos.
    p.on('console', (m) => m.type() === 'error' && !/Failed to load resource/.test(m.text()) && this.anota('erro de console', m.text().split('\n')[0].slice(0, 160), ''));
    p.on('pageerror', (e) => this.anota('erro de console', e.message.split('\n')[0].slice(0, 160), (e.stack ?? '').split('\n')[1]?.trim() ?? ''));
  }
  rota(u) {
    return new URL(u).pathname.replace('/api/v1', '').replace(/[0-9a-f]{8}-[0-9a-f-]{27}/g, '{id}');
  }
  anota(tipo, onde, detalhe) {
    anota(this.tela, tipo, onde, detalhe, this.pessoa.quem, this.largura);
  }
  /** Espera a tela assentar: nada pendente por um instante, e nunca para sempre. */
  assenta(minimo = 160) {
    return crono('assenta', () => this.#assenta(minimo));
  }
  async #assenta(minimo) {
    await this.p.waitForFunction((q) => (window.__voa ? ((window.__quieto = 0), false) : (window.__quieto ||= performance.now()) + q < performance.now()), minimo, { polling: 40, timeout: 5000 })
      .catch(async () => {
        // Quem não sossega em 5 segundos está pedindo a mesma coisa sem parar, ou o servidor demora demais.
        const [n, r] = await this.p.evaluate(() => { const m = {}; for (const [t, u] of window.__pediu ?? []) if (t > performance.now() - 4000) m[u] = (m[u] ?? 0) + 1; return Object.entries(m).map(([u, n]) => [n, u]).sort((a, b) => b[0] - a[0])[0] ?? [0, '']; });
        this.anota('não sossega', r ? this.rota(new URL(r, this.p.url()).href) : this.tela, `${n} pedidos em 4 segundos`);
      });
    await this.p.evaluate(() => new Promise((ok) => requestAnimationFrame(() => requestAnimationFrame(ok))));
  }
  async foto(nome) {
    if (!opcao('fotos')) return;
    fs.mkdirSync(opcao('fotos'), { recursive: true });
    await this.p.screenshot({ path: path.join(opcao('fotos'), `${nome}-${this.pessoa.quem}-${this.largura}.png`.replace(/[^\w.-]+/g, '_')) });
  }
  async vai(caminho) {
    await this.p.evaluate((c) => {
      if (c.startsWith('#')) location.hash = c;
      else {
        history.pushState(null, '', c);
        dispatchEvent(new PopStateEvent('popstate'));
      }
    }, caminho);
    await this.assenta(240);
  }
  mede(...x) {
    return crono('mede', () => this.#mede(...x));
  }
  async #mede(larguras, onde, dedo, dentro) {
    for (const w of larguras) {
      this.largura = w;
      await this.p.setViewportSize({ width: w, height: ALTURA[w] });
      await this.p.waitForTimeout(90);
      const antes = achados.size;
      const ve = () => crono('olha', () => this.p.evaluate(olha, { dedo, dentro }));
      let torto = await ve();
      // A janela acabou de mudar de tamanho: o que rola de lado tem uma segunda chance de assentar.
      if (torto.some((t) => t.tipo === 'rola de lado')) {
        await this.p.waitForTimeout(400);
        torto = await ve();
      }
      for (const a of torto) anota(a.moldura ? (this.pessoa.casa === 'painel' ? 'moldura da plataforma' : 'moldura') : onde, a.tipo, a.onde, a.detalhe, this.pessoa.quem, w);
      if (achados.size > antes) await this.foto(onde);
    }
    await this.p.setViewportSize({ width: larguras[0], height: ALTURA[larguras[0]] });
    this.largura = larguras[0];
  }
  fecha() {
    return crono('fecha', () => this.#fecha());
  }
  async #fecha() {
    for (let i = 0; i < 4 && (await quantosAbertos(this.p)); i++) {
      await this.p.keyboard.press('Escape');
      await this.p.waitForTimeout(260);
    }
    return !(await quantosAbertos(this.p));
  }
}

const base32 = (t) => { let b = 0; let v = 0; const o = []; for (const c of t.replace(/[\s=-]/g, '').toUpperCase()) { v = (v << 5) | 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(c); b += 5; if (b >= 8) o.push((v >> (b -= 8)) & 255); } return Buffer.from(o); };
function codigo(segredo) {
  const n = Buffer.alloc(8);
  n.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000)));
  const h = createHmac('sha1', base32(segredo)).update(n).digest();
  return String((h.readUInt32BE(h[19] & 15) & 0x7fffffff) % 1e6).padStart(6, '0');
}
async function entra(b, g) {
  const c = await b.newContext({ reducedMotion: 'reduce' });
  const p = await c.newPage();
  await p.goto(`http://${g.casa}.localhost:${PORTA}/`);
  const manda = (r, corpo) => p.evaluate(async ([r, corpo]) => { const x = await fetch(`/api/v1${r}`, { method: 'POST', headers: { 'x-silvea': '1', 'content-type': 'application/json' }, body: JSON.stringify(corpo) }); return { st: x.status, v: await x.json().catch(() => null) }; }, [r, corpo]);
  const senha = 'silvea-exemplo';
  if (g.casa === 'painel') {
    const { v } = await manda('/plataforma/entrar', { email: 'equipe@silvea.exemplo', senha });
    const { v: l } = await manda('/plataforma/entrar/ligar', { passe: v.passe });
    const r = await manda('/plataforma/entrar/codigo', { passe: v.passe, codigo: codigo(l.segredo) });
    if (r.st !== 200) throw new Error(`A plataforma não abriu: ${r.st}`);
  } else {
    const r = await manda('/entrar', { email: `${g.quem}@${g.casa}.exemplo`, senha });
    if (r.st >= 300) throw new Error(`${g.quem} não entrou: ${r.st}`);
  }
  const estado = await c.storageState();
  await c.close();
  return estado;
}
async function abre(b, g, dedo, largura) {
  const c = await b.newContext({ storageState: g.estado, reducedMotion: 'reduce', hasTouch: dedo, isMobile: dedo, viewport: { width: largura, height: ALTURA[largura] }, locale: 'pt-BR', timezoneId: 'America/Sao_Paulo' });
  const a = new Aba(await c.newPage(), g);
  a.largura = largura;
  if (ESCURA) await a.p.addInitScript(() => localStorage.setItem('silvea:tela', 'escura'));
  await a.p.addInitScript(() => {
    window.__voa = 0;
    const f = window.fetch;
    window.fetch = (...x) => {
      window.__voa++;
      window.__pediu = [...(window.__pediu ?? []).slice(-300), [performance.now(), String(x[0])]];
      return f(...x).finally(() => setTimeout(() => window.__voa--, 20));
    };
  });
  await a.p.goto(`http://${g.casa}.localhost:${PORTA}/`);
  await a.assenta(300);
  return a;
}

/** Os botões de agora, um de cada tipo: dez linhas iguais abrem a mesma coisa. */
const botoes = (p) => p.evaluate((nao) => {
  const RE = new RegExp(nao, 'i');
  for (const e of document.querySelectorAll('[data-robo]')) e.removeAttribute('data-robo');
  const vistos = new Set();
  let i = 0;
  const l = [];
  for (const e of document.querySelectorAll('.cabeca button, header button, .barra button, main button, main [role=tab], main a[href*="?"], main tbody tr')) {
    const r = e.getBoundingClientRect();
    if (!e.checkVisibility({ opacityProperty: true, visibilityProperty: true }) || !r.width || !r.height || e.disabled || e.closest('dialog, [inert], .so-leitor') || e.matches('[role=switch], [role=checkbox]')) continue;
    const nome = (e.getAttribute('aria-label') ?? e.textContent).replace(/\s+/g, ' ').trim();
    if (RE.test(nome)) continue;
    const irmaos = e.parentElement.closest('li, tr, td, [role=group], [role=tablist], [role=radiogroup]') || e.tagName === 'TR';
    // Em lista, o tipo é a classe. Solto, o nome conta.
    const marca = `${e.closest('[class]')?.className} ${e.parentElement.className} ${irmaos ? '' : nome.replace(/\d+/g, '')}`;
    if (vistos.has(marca)) continue;
    vistos.add(marca);
    e.setAttribute('data-robo', String(++i));
    l.push({ i, nome: nome.slice(0, 40), marca, moldura: !e.closest('main') });
  }
  return l;
}, NAO_TOCA.source);

const tocados = new Set();
/** `/pacientes/0a1b...` vira `pacientes/{id}`: a mesma tela, seja quem for. */
const molde = (u) => new URL(u).pathname.slice(1).replace(/[0-9a-f]{8}-[0-9a-f-]{27}/g, '{id}');
async function pops(a, tela, dedo, larguras, achou = () => {}) {
  const inicio = a.p.url();
  let feitos = 0;
  const alvo = await botoes(a.p);
  for (const b of alvo) {
    // O menu e o cabeçalho são os mesmos em toda tela: uma vez basta.
    const casa = b.moldura ? 'moldura' : tela;
    const k = `${a.pessoa.casa === 'painel'}${casa}|${dedo}|${b.marca}`;
    if (feitos >= POPS || tocados.has(k)) continue;
    tocados.add(k);
    // A tela pode ter redesenhado: acha de novo pela mesma marca.
    if (!(await a.p.$(`[data-robo="${b.i}"]`))) {
      // A numeração é refeita inteira: os que ainda faltam também mudam de número.
      const novos = new Map((await botoes(a.p)).map((x) => [x.marca, x.i]));
      for (const x of alvo) x.i = novos.get(x.marca) ?? 0;
      if (!b.i) continue;
    }
    // A tela abriu uma gaveta por conta própria: o resto está atrás dela.
    if (await quantosAbertos(a.p)) break;
    // Um clique de antes pode ter resolvido este.
    if (await a.p.$(`[data-robo="${b.i}"]:disabled`)) continue;
    a.tela = `${casa} > ${b.nome}`;
    const url = a.p.url();
    // O recado que passa no pé some sozinho: não conta como coisa que cobre.
    await a.p.evaluate(() => document.querySelector('.recado .fecha')?.click());
    try {
      // Botão que só aparece com o mouse em cima: chega perto antes, como a pessoa faz.
      const c = await (await a.p.$(`[data-robo="${b.i}"]`))?.boundingBox();
      if (c) await a.p.mouse.move(c.x + c.width / 2, c.y + c.height / 2);
      await crono('clica', () => a.p.click(`[data-robo="${b.i}"]`, { timeout: 4000 }));
    } catch (e) {
      a.anota('não dá para tocar', b.nome, /<[^>]+>[^\n]*intercepts[^\n]*/.exec(e.message)?.[0].replace(/ svelte-\w+|\x1b\[\d+m/g, '').slice(0, 140) ?? 'ele não para quieto ou sumiu');
      await a.foto(`tocar-${b.nome}`);
      continue;
    }
    await a.assenta();
    if (await quantosAbertos(a.p)) {
      feitos++;
      await a.mede(larguras, a.tela, dedo, true);
      if (!(await a.fecha())) {
        a.anota('Esc não fecha', b.nome, '');
        await a.p.goto(inicio);
        await a.assenta(300);
      }
    } else if (a.p.url() !== url || (await a.p.evaluate(() => document.activeElement?.getAttribute('role') === 'tab'))) {
      feitos++;
      await a.mede(larguras, a.tela, dedo, false);
    }
    if (/\{id\}/.test(molde(a.p.url()))) achou(a.p.url());
    if (new URL(a.p.url()).pathname !== new URL(inicio).pathname || new URL(a.p.url()).search !== new URL(inicio).search) await a.vai(inicio.slice(new URL(inicio).origin.length));
  }
  a.tela = tela;
}

async function telas(b, g) {
  const tudo = [...fs.readFileSync(path.join(RAIZ, 'web/src/nucleo/telas.ts'), 'utf8').matchAll(/raiz: '(\w+)'/g)].map((m) => `/${m[1]}`);
  // O painel diz as próprias telas no menu dele: tela nova entra na volta sozinha.
  const doPainel = [...fs.readFileSync(path.join(RAIZ, 'web/src/plataforma/menu.ts'), 'utf8').split('const ANTIGO')[0].matchAll(/\{ v: '(\w+)'/g)].map((m) => `#${m[1]}`);
  const minhas = (g.casa === 'painel' ? doPainel : tudo).filter((t) => !lista('telas') || lista('telas').includes(t.slice(1)));
  let vistas = 0;
  for (const { dedo, larguras } of MAOS) {
    const a = await abre(b, g, dedo, larguras[0]);
    const dentro = new Map();
    for (const t of minhas) {
      a.tela = t.slice(1);
      await a.vai(t);
      if (t[0] === '/' && !new URL(a.p.url()).pathname.startsWith(t)) continue;
      vistas++;
      const nome = g.casa === 'painel' ? `plataforma ${t.slice(1)}` : t.slice(1);
      a.tela = nome;
      await a.mede(larguras, nome, dedo, false);
      // Clicar às vezes leva para dentro de alguém: a ficha, o atendimento, a receita. Vê uma de cada depois.
      const achou = (u) => dentro.has(molde(u)) || dentro.set(molde(u), new URL(u).pathname);
      await pops(a, nome, dedo, larguras, achou);
      for (const h of await a.p.evaluate(() => [...document.querySelectorAll('main a[href]')].map((x) => x.href))) if (/\{id\}/.test(molde(h))) achou(h);
      await a.fecha();
      parcial();
    }
    for (const [nome, caminho] of dentro) {
      a.tela = nome;
      await a.vai(caminho);
      if (molde(a.p.url()) !== nome) continue;
      // Tem quem more numa gaveta: aí o que se mede é ela, e o resto está atrás.
      const gaveta = (await quantosAbertos(a.p)) > 0;
      await a.mede(larguras, nome, dedo, gaveta);
      if (!gaveta) await pops(a, nome, dedo, larguras);
      await a.fecha();
      parcial();
    }
    await a.p.context().close();
  }
  return vistas;
}

/* ---------- Teclado ---------- */
const TECLADO = [
  ['marina', 'agenda'], ['bia', 'pacientes'], ['bia', 'pacientes', /./], ['marina', 'atendimento'], ['marina', 'atendimento', /Voltar|Continuar|Atender/],
  ['nico', 'caixa'], ['marina', 'receita'], ['marina', 'receita', /Rascunho|Escrever/],
];
/** Como o elemento em foco se mostra agora. Fica guardado para comparar com ele mesmo sem foco. */
const foco = (p) => p.evaluate(() => {
  const jeito = (e) => { const s = getComputedStyle(e); const d = getComputedStyle(e, '::after'); return [s.outlineStyle === 'none' ? '' : `${s.outlineWidth}${s.outlineColor}`, s.boxShadow, s.borderColor, s.backgroundColor, d.opacity, d.boxShadow, d.outlineStyle].join('|'); };
  const roda = (e) => [e, e.parentElement, e.parentElement?.parentElement, e.nextElementSibling].filter(Boolean).map(jeito).join('#');
  // A janela que acaba de abrir segura o foco inteira: ela mesma é o que se vê.
  // O contorno chega andando: mede onde ele para.
  for (const m of document.getAnimations()) try { m.finish(); } catch { /* sem fim */ }
  const velho = window.__foco;
  const apagado = velho?.e.isConnected && document.activeElement !== velho.e ? { nome: velho.nome, igual: !velho.e.matches('.carta-pop, #tela') && roda(velho.e) === velho.jeito && !/^[1-9]/.test(velho.jeito) } : null;
  const e = document.activeElement;
  if (!e || e === document.body) { window.__foco = null; return { corpo: true, apagado }; }
  const r = e.getBoundingClientRect();
  const x = Math.min(innerWidth - 1, Math.max(0, r.left + r.width / 2));
  const y = Math.min(innerHeight - 1, Math.max(0, r.top + Math.min(r.height / 2, 30)));
  const cima = document.elementFromPoint(x, y);
  const nome = `${e.tagName.toLowerCase()} ${(e.getAttribute('aria-label') ?? e.labels?.[0]?.textContent ?? e.textContent ?? '').replace(/\s+/g, ' ').trim().slice(0, 40)}`;
  window.__foco = { e, nome, jeito: roda(e) };
  window.__ids ??= new WeakMap();
  if (!window.__ids.has(e)) window.__ids.set(e, (window.__n = (window.__n ?? 0) + 1));
  return {
    n: window.__ids.get(e), nome, papel: e.getAttribute('role'), tipo: e.type, apagado, noPop: !!e.closest('dialog[open]'), naTela: !!e.closest('main'), abre: /^(BUTTON|TR)$/.test(e.tagName),
    fora: r.bottom <= 0 || r.top >= innerHeight || r.right <= 0 || r.left >= innerWidth || !r.width,
    porQuem: cima ? `${cima.tagName.toLowerCase()} ${String(cima.className?.baseVal ?? cima.className).split(' ')[0]}` : '',
    coberto: !!cima && !e.contains(cima) && !cima.contains(e) && ![...(e.labels ?? [])].some((l) => l.contains(cima)) && !cima.closest('label')?.contains(e),
  };
});

async function teclado(b, g, tela, ficha) {
  const a = await abre(b, g, false, 1440);
  a.tela = `teclado ${tela}`;
  await a.vai(`/${tela}`);
  const { p } = a;
  if (ficha) {
    // Entra em alguém pelo caminho que a tela oferece.
    const ha = [p.locator(`main a[href^="/${tela}/"]:visible`), p.locator('main button:visible')];
    for (const l of ha) {
      const x = l.filter({ hasText: ficha }).first();
      if (!(await x.count())) continue;
      await x.click();
      break;
    }
    await a.assenta(400);
    if (!molde(p.url()).startsWith(`${tela}/`)) {
      await p.context().close();
      return { paradas: 0, abertos: 0 };
    }
    a.tela = `teclado ${tela}/{id}`;
  }
  const vistos = new Set();
  let paradas = 0;
  let abertos = 0;
  let passado = 0;
  const confere = (f) => {
    if (f.apagado?.igual) a.anota('foco que não se vê', f.apagado.nome, '');
    if (f.fora) a.anota('foco fora da vista', f.nome, '');
    else if (f.coberto) a.anota('foco coberto', f.nome, `por ${f.porQuem}`);
  };
  await p.evaluate(() => document.getElementById('tela')?.focus());
  for (let i = 0; i < 200; i++) {
    await p.keyboard.press('Tab');
    const f = await foco(p);
    if (f.corpo) { if (i > 3) break; continue; }
    confere(f);
    if (f.n === passado) a.anota('Tab não sai daqui', f.nome, '');
    if (vistos.has(f.n)) break;
    passado = f.n;
    vistos.add(f.n);
    paradas++;
    // Setas: quem é grupo tem de andar com elas.
    if (f.papel === 'radio' || f.papel === 'tab') {
      const url = p.url();
      await p.keyboard.press('ArrowRight');
      await a.assenta(80);
      let g2 = await foco(p);
      if (g2.n === f.n) {
        await p.keyboard.press('ArrowDown');
        g2 = await foco(p);
      }
      if (g2.corpo) a.anota('seta perde o foco', f.nome, '');
      else if (g2.n === f.n) a.anota('seta não anda', f.nome, '');
      else vistos.add(g2.n);
      await p.keyboard.press('ArrowLeft');
      await a.assenta(80);
      if (p.url() !== url) await a.assenta(200);
      continue;
    }
    if (!f.abre || NAO_TOCA.test(f.nome) || abertos >= 12) continue;
    // Enter em quem abre: o foco entra, não escapa, e volta para cá.
    const antes = p.url();
    await p.evaluate(() => (window.__dono = document.activeElement));
    await p.keyboard.press('Enter');
    await a.assenta(120);
    if (await quantosAbertos(p)) {
      abertos++;
      let d = await foco(p);
      if (!d.noPop) a.anota('foco não entra no pop-out', f.nome, d.nome ?? 'página');
      const la = new Set();
      for (let j = 0; j < 60; j++) {
        await p.keyboard.press('Tab');
        d = await foco(p);
        if (d.corpo) continue;
        confere(d);
        if (!d.noPop) { a.anota('foco escapa do pop-out', f.nome, d.nome); break; }
        if (la.has(d.n)) break;
        la.add(d.n);
      }
      if (!(await a.fecha())) { a.anota('Esc não fecha', f.nome, ''); break; }
      const volta = await p.evaluate(() => ({ certo: document.activeElement === window.__dono, vivo: window.__dono?.isConnected, onde: (document.activeElement?.getAttribute('aria-label') ?? document.activeElement?.textContent ?? '').replace(/\s+/g, ' ').trim().slice(0, 40) || document.activeElement?.tagName }));
      if (!volta.certo && volta.vivo) a.anota('foco não volta para quem abriu', f.nome, `ficou em ${volta.onde}`);
      if (!volta.certo) await p.evaluate(() => window.__dono?.focus());
    } else if (p.url() !== antes && new URL(p.url()).pathname !== new URL(antes).pathname) {
      await p.goBack();
      await a.assenta(240);
      await p.evaluate((n) => [...document.querySelectorAll('main button, main tr, main a')].find((e) => `${e.tagName.toLowerCase()} ${(e.getAttribute('aria-label') ?? e.textContent).replace(/\s+/g, ' ').trim().slice(0, 40)}` === n)?.focus(), f.nome);
    }
    await foco(p);
  }
  await p.context().close();
  return { paradas, abertos };
}

/** Uma linha por coisa torta, debaixo da tela em que ela está. */
function conta() {
  const porTela = Map.groupBy([...achados.values()], (a) => a.tela);
  return [...porTela].sort(([a], [c]) => a.localeCompare(c)).map(([tela, l]) => `\n${tela}\n${l.sort((x, y) => x.tipo.localeCompare(y.tipo))
    .map((a) => `  ${a.tipo}: ${a.onde}${a.detalhe ? ` (${a.detalhe})` : ''} [${[...a.larguras].join(' ')}] ${[...a.quem].join(' ')}`).join('\n')}`).join('\n');
}
/** Com `--fotos`, a conta até aqui fica num arquivo: dá para ir consertando enquanto ele anda. */
const parcial = () => opcao('fotos') && (fs.mkdirSync(opcao('fotos'), { recursive: true }), fs.writeFileSync(path.join(opcao('fotos'), 'ate-aqui.txt'), conta()));

/* ---------- O banco e o servidor dele ---------- */
function roda(cmd, args, extra = {}) {
  const r = spawnSync(cmd, args, { encoding: 'utf8', maxBuffer: 1 << 28, ...extra });
  if (r.status !== 0) throw new Error(`${cmd} falhou: ${(r.stderr || r.error?.message || '').slice(-600)}`);
}
async function monta() {
  if (!fs.existsSync(PROGRAMA)) throw new Error(`Falta ${PROGRAMA}: rode cargo build -p silvea.`);
  if (!fs.existsSync(path.join(RAIZ, 'web/dist/index.html'))) throw new Error('Falta web/dist: rode npm run build em web/.');
  roda('psql', [`${POSTGRES}/postgres`, '-qc', `drop database if exists ${BANCO}`, '-c', `create database ${BANCO}`]);
  const env = { ...process.env, SILVEA_BANCO: `${POSTGRES}/${BANCO}`, SILVEA_PORTA: String(PORTA), SILVEA_COOKIE_SEGURO: 'false', SILVEA_COFRE: randomBytes(32).toString('hex'), SILVEA_WEB: path.join(RAIZ, 'web/dist'), SILVEA_REGISTRO: 'error' };
  delete env.SILVEA_MIGRACOES;
  roda(PROGRAMA, ['migrar'], { env });
  for (const f of ['exemplo', 'exemplo-historia', 'exemplo-areas', 'exemplo-para-casa', 'exemplo-nutricao-fora', 'exemplo-veterinaria-funda', 'exemplo-contas', 'exemplo-dinheiro', 'exemplo-painel']) roda('psql', [`${POSTGRES}/${BANCO}`, '-q', '-v', 'ON_ERROR_STOP=1', '-f', path.join(RAIZ, `banco/${f}.sql`)], { stdio: ['ignore', 'ignore', 'pipe'] });
  const s = spawn(PROGRAMA, [], { env, stdio: ['ignore', 'pipe', 'inherit'] });
  s.stdout.on('data', (d) => String(d).split('\n').filter((l) => l.includes('"ERROR"')).forEach((l) => anota('servidor', 'erro no registro', l.slice(0, 200), '', '', 0)));
  for (let i = 0; i < 60; i++) {
    if (s.exitCode !== null) throw new Error(`O servidor não subiu. A porta ${PORTA} está livre?`);
    if (await fetch(`http://127.0.0.1:${PORTA}/`).then(() => true, () => false)) return s;
    await new Promise((ok) => setTimeout(ok, 250));
  }
  s.kill();
  throw new Error('O servidor não respondeu em 15 segundos.');
}

(async () => {
  let s;
  let b;
  const inicio = Date.now();
  // Parado no meio, desliga o que ligou.
  for (const x of ['SIGINT', 'SIGTERM']) process.once(x, () => { s?.kill(); console.error(gasto); process.exit(1); });
  try {
    s = await crono('monta', monta);
    b = await chromium.launch({ args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'] });
    for (const g of GENTE) {
      g.estado = await entra(b, g);
      if (opcao('so') !== 'teclado') {
        const t = Date.now();
        const n = await telas(b, g);
        console.error(`${g.quem}: ${n / 1} telas em ${Math.round((Date.now() - t) / 1000)} s, ${achados.size} achados até aqui`);
      }
      if (opcao('so') !== 'telas')
        for (const [, tela, ficha] of TECLADO.filter(([q, t]) => q === g.quem && (!lista('telas') || lista('telas').includes(t)))) {
          const r = await teclado(b, g, tela, ficha);
          console.error(`teclado ${tela}${ficha ? '/{id}' : ''}: ${r.paradas} paradas, ${r.abertos} pop-outs`);
        }
    }
  } finally {
    await b?.close();
    if (s) {
      s.kill();
      await new Promise((ok) => (s.exitCode === null ? s.once('exit', ok) : ok()));
      spawnSync('psql', [`${POSTGRES}/postgres`, '-qc', `drop database if exists ${BANCO} with (force)`]);
    }
  }
  console.error(gasto);
  console.log(conta());
  console.log(`\n${achados.size ? `${achados.size} coisas para acertar em ${new Set([...achados.values()].map((a) => a.tela)).size} telas` : 'Nada torto'}, ${Math.round((Date.now() - inicio) / 1000)} s`);
  process.exitCode = achados.size ? 1 : 0;
})().catch((e) => {
  console.error(e.message);
  process.exitCode = 1;
});
