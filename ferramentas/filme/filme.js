/* O filme é uma função do tempo: quadro(t) põe tudo no lugar, sem guardar nada. Por isso ele anda para trás de verdade
   na cena do desfazer, e grava.js tira os quadros em qualquer ordem. Aberto no navegador, toca sozinho.
   A linha do dia é o cenário: tudo pendura dela, e tudo volta para ela. */
const $ = (id) => document.getElementById(id);
const L = window.LUGAR, R = window.ROLO;
const [LARG, ALT] = [1360, 850];
const DURA = 66;

// A curva do produto: sai rápido, assenta devagar.
const f3 = (a, b, t) => 3 * a * t * (1 - t) ** 2 + 3 * b * t * t * (1 - t) + t ** 3;
const curva = (x) => {
  if (x <= 0) return 0;
  if (x >= 1) return 1;
  let [a, b] = [0, 1];
  for (let i = 0; i < 24; i++) { const m = (a + b) / 2; f3(0.22, 0.36, m) < x ? (a = m) : (b = m); }
  return f3(1, 1, a);
};
const macia = (x) => (x = Math.min(1, Math.max(0, x)), x * x * (3 - 2 * x));
const trecho = (t, a, b) => Math.min(1, Math.max(0, (t - a) / (b - a)));
const entre = (a, b, p) => a + (b - a) * p;
const acaso = (i, k = 0) => { const s = Math.sin(i * 127.1 + k * 311.7) * 43758.5453; return s - Math.floor(s); };
/** Valor que anda entre paradas [tempo, valor, duração da chegada]. */
const anda = (t, v) => v.reduce((a, [em, x, d = 1.2, m]) => entre(a, x, (m ? macia : curva)(trecho(t, em, em + d))), v[0][1]);
const el = (cl, pai) => { const e = document.createElement('div'); e.className = cl; pai.append(e); return e; };

/* ---------- As telas ---------- */
const IMG = {};
const pega = (n) => (IMG[n] ??= (() => { const i = new Image(); i.src = `telas/${n}${/\.jpg$/.test(n) ? '' : '.png'}`; return i; })());
const rolo = (n) => R[n].map((_, i) => `${n}-${i}.jpg`);
const meio = (l) => L[l].slice(0, 2);

/* Cada cena é uma janela que nasce de um traço da linha. `caixa` são paradas [t, x, y, largura, altura].
   `olha` são paradas da câmera [t, centro x, centro y, largura da tela que cabe, duração].
   `muda` é o que acontece na tela: a onda sai do ponto do toque e o estado novo vem com ela. */
const TODA = [96, 276, 1728, 900], LADO = [662, 276, 1162, 900], FONE = [150, 300, 430, 860];
const CENAS = [
  { // O dia nasce, alguém desmarca, a vaga é de quem espera.
    de: 4.8, ate: 19.2, x: 60, nasce: 'dia', caixa: [[4.8, ...TODA], [9.6, ...LADO], [14.4, ...TODA]],
    olha: [[4.8, 656, 420, 960], [6.6, 600, 380, 860, 2.4], [9.4, 640, 590, 690, 1.3], [13.1, 1010, 640, 700, 1], [14.4, 1040, 640, 760, 1], [14.95, 676, 230, 700, .8], [17.35, 560, 520, 720, 1]],
    muda: [{ em: 4.8, i: 'agenda' }, { em: 12.75, rolo: 'abre' }, { em: 14.2, i: 'abriu', seca: 1 }, { em: 15.0, i: 'quem', de: 'ver' }, { em: 16.2, i: 'chamou', de: 'chama' }, { em: 17.4, i: 'odete', de: 'aceitou' }],
    toques: [{ em: 15.0, l: 'ver' }, { em: 16.2, l: 'chama' }, { em: 17.4, l: 'aceitou' }],
  },
  { fone: 1, de: 9.6, ate: 14.4, x: 60, caixa: [[9.6, ...FONE]], muda: [{ em: 9.6, i: 'selma0' }, { em: 11.1, i: 'selma1', de: 'nao' }, { em: 12.3, i: 'selma2', de: 'so' }], toques: [{ em: 11.1, l: 'nao' }, { em: 12.3, l: 'so' }] },
  { // Chegou, um toque. E o pagamento ali mesmo.
    de: 19.2, ate: 26.4, x: 32.5, caixa: [[19.2, ...LADO], [22.8, ...TODA]],
    olha: [[19.2, 680, 380, 620], [20.4, 690, 390, 560, 2], [22.5, 690, 430, 860, 1], [23.6, 560, 470, 840, 1.2]],
    muda: [{ em: 19.2, i: 'espera' }, { em: 20.75, i: 'chegou', de: 'angela' }, { em: 22.8, i: 'horario', de: 'angela' }, { em: 23.6, i: 'recebe0', de: 'receber' }, { em: 24.2, i: 'recebe1', de: 'pix' }, { em: 25.0, i: 'recebeu', de: 'viu' }],
    toques: [{ em: 22.8, l: 'angela' }, { em: 23.6, l: 'receber' }, { em: 24.2, l: 'pix' }, { em: 25.0, l: 'viu' }],
  },
  { fone: 1, de: 19.2, ate: 22.8, x: 32.5, caixa: [[19.2, ...FONE]], muda: [{ em: 19.2, i: 'angela0' }, { em: 20.4, rolo: 'agua' }, { em: 21.4, i: 'angela1', seca: 1 }], toques: [{ em: 20.4, l: 'cheguei' }] },
  { // A consulta: antes de entrar, a folha, a sugestão, o corpo.
    de: 26.4, ate: 38.4, x: 30, caixa: [[26.4, ...TODA], [34.3, 96, 276, 900, 900]],
    olha: [[26.4, 570, 560, 800], [27.2, 570, 520, 700, 1.6], [28.6, 590, 420, 720, .9], [31.2, 685, 440, 820, 1.2], [32.9, 900, 560, 800, 1.2], [34.3, 530, 470, 540, 1]],
    muda: [{ em: 26.4, i: 'bruno' }, { em: 28.8, i: 'folha0', de: [400, 160] }, ...Array.from({ length: 8 }, (_, i) => ({ em: 29.1 + i * 0.26, i: 'folha' + (i + 1), seca: 1 })), { em: 31.2, rolo: 'sugere' }, { em: 32.6, i: 'folha9', seca: 1 }, { em: 32.7, i: 'doi', de: 'marca' }, { em: 33.9, i: 'marcou', de: 'marcar' }],
    toques: [{ em: 32.7, l: 'marca' }, { em: 33.9, l: 'marcar' }],
  },
  { puro: L.corpo.slice(2), de: 34.4, ate: 38.4, x: 30, caixa: [[34.4, 1036, 276, 788, 900]], muda: [{ em: 34.4, rolo: 'corpo' }], toques: [] },
  { // Errou? A pergunta do dinheiro, o porquê e o PIN.
    de: 43.2, ate: 48.9, x: 32.5, caixa: [[43.2, ...TODA]],
    olha: [[43.2, 700, 440, 860], [44.2, 800, 440, 740, .8], [44.95, 990, 545, 850, .9], [46.4, 1010, 650, 800, .9]],
    muda: [{ em: 43.2, i: 'pagou' }, { em: 45.0, i: 'pergunta', de: 'desfaz' }, { em: 46.0, i: 'junto', de: 'junto' }, ...[1, 2, 3, 4].map((k) => ({ em: 46.4 + k * 0.12, i: 'porque' + k, seca: 1 })), ...[1, 2, 3, 4].map((k) => ({ em: 47.1 + k * 0.15, i: 'pin' + k, seca: 1 }))],
    toques: [{ em: 45.0, l: 'desfaz' }, { em: 46.0, l: 'junto' }, { em: 48.0, l: 'confirma' }],
  },
  { de: 53.25, ate: 55.2, x: 32.5, caixa: [[53.25, ...TODA]], olha: [[53.25, 690, 480, 700], [53.25, 690, 560, 780, 2]], muda: [{ em: 53.25, i: 'voltou' }] },
  { de: 55.8, ate: 60.6, x: 97, cor: '#f9b52b', caixa: [[55.8, ...TODA]],
    olha: [[55.8, 680, 285, 960], [56.8, 680, 440, 740, 1], [58.15, 680, 372, 820, 1.1]],
    muda: [{ em: 55.8, i: 'noite' }, { em: 56.8, i: 'fecha2', de: 'fechar0' }, { em: 58.2, rolo: 'festa', de: 'encerra' }],
    toques: [{ em: 56.8, l: 'fechar0' }, { em: 58.2, l: 'encerra' }] },
];
for (const c of CENAS) {
  c.e = el('janela', $('cenas'));
  c.dentro = el('tela', c.e);
  [c.lw, c.lh] = c.fone ? [390, 780] : c.puro ?? [LARG, ALT];
  c.puro ??= c.fone;
  c.dentro.style.width = c.lw + 'px'; c.dentro.style.height = c.lh + 'px';
  for (const m of c.muda) {
    m.fotos = (m.rolo ? rolo(m.rolo) : [m.i]).map(pega);
    m.e = m.fotos.map((f) => { const i = f.cloneNode(); i.style.cssText = `position:absolute;left:0;top:0;width:${c.lw}px;height:${c.lh}px;visibility:hidden`; c.dentro.append(i); return i; });
    m.ponto = Array.isArray(m.de) ? m.de : m.de ? meio(m.de) : null;
  }
  c.onda = el('onda', c.dentro);
  c.tinge = el('tinge', c.e);
}

/* ---------- A linha do dia ---------- */
const chave = (d) => `${d.x}|${d.f}`;
const junta = new Map();
for (const n of ['dia0', 'dia1', 'dia2', 'dia3', 'dia4', 'dia5']) for (const d of L[n]) if (!junta.has(chave(d) + (n > 'dia1' && d.x === 60 && d.f === 0 ? 'b' : ''))) junta.set(chave(d) + (n > 'dia1' && d.x === 60 && d.f === 0 ? 'b' : ''), { ...d });
const TRACOS = [...junta.entries()].map(([k, d], i) => ({ ...d, k, i, e: Object.assign(el('traco', $('tracos')), {}) }));
const selma = TRACOS.find((d) => d.k === '60|0'), odete = TRACOS.find((d) => d.k === '60|0b'), angela = TRACOS.find((d) => d.x === 32.5 && d.f === 1);
const PROF = [...new Set(L.cartoes.map((c) => Math.round(c.x)))].sort((a, b) => a - b);
const CARTAS = L.cartoes.map((c) => ({ ...c, f: PROF.indexOf(Math.round(c.x)) })).sort((a, b) => a.f - b.f || a.y - b.y);
{
  const porFila = [0, 1, 2].map((f) => TRACOS.filter((d) => d.f === f && d !== odete).sort((a, b) => a.x - b.x));
  const conta = [0, 0, 0];
  for (const c of CARTAS) { c.traco = porFila[c.f][conta[c.f]++]; c.tapa = el('carta', $('cartas')); c.e = el('carta', $('cartas')); c.e.style.background = c.traco.c; }
}
/* O relógio da história, em minutos do dia. */
const MIN = [[0, 480], [3.7, 620, 1.3], [19.2, 648, 1.4], [26.4, 658, 1.2], [38.4, 664, 1.2], [43.2, 666, .8], [50.3, 647, 2, 1], [52.9, 666, .8], [55.2, 1076, 2.2]];
/* Onde a linha está na tela, a grossura dela e que pedaço do dia se vê. */
const PE = [[0, 700], [3.4, 236, 1.3], [48.5, 740, .9], [52.85, 236, .8], [60.7, 470, 1]];
const GROSSO = [[0, 2.5], [3.4, 1, 1.3], [48.5, 3.6, .9], [52.85, 1, .8], [60.7, 1.6, 1]];
const VE = [[0, 0, 100], [48.5, 27, 35.6, .9], [52.85, 0, 100, .8]];

const BANDEIRAS = [
  { min: 648.6, t: 'Chegou', s: 'Ângela, pelo celular', some: 51.98 },
  { min: 657, t: 'R$ 350 no Pix', s: 'Recebido no balcão', some: 51.24 },
].map((b) => { const e = el('bandeira', $('bandeiras')); e.innerHTML = `<b>${b.t}</b><small>${b.s}</small><i></i>`; return { ...b, e }; });

/* ---------- Os papéis ---------- */
/* A receita sai da linha até a assinatura: a folha para de aparecer em CORTE, medido na largura de 640. */
const CORTE = 347;
const PAPEIS = [['comprovante', 70, 620, -2.4], ['orcamento', 1230, 620, 2.2], ['receita', 0, 640, 0]].map(([n, x, w, g], i) => {
  const e = el('papel', $('papeis')), f = pega('papel-' + n).cloneNode();
  e.style.cssText = `left:${x}px;width:${w}px;height:${n === 'receita' ? CORTE : w * 1.414}px;overflow:hidden`; f.style.cssText = `display:block;width:${w}px`; e.append(f);
  return { e, i, w, g, n };
});
$('papeis').style.cssText = 'left:0;top:238px;width:1920px;height:842px;overflow:hidden';

/* ---------- As frases ---------- */
const FRASES = [
  { de: -9, ate: 2.35, y: 330, t: 128, f: 'O dia estava pronto.' },
  { de: 2.4, ate: 4.2, y: 330, t: 128, f: 'Aí o telefone tocou.' },
  { de: 4.2, ate: 9.3, f: 'O dia inteiro numa linha.' },
  { de: 9.7, ate: 14.1, f: 'Alguém desmarca pelo celular.' },
  { de: 14.5, ate: 18.9, f: 'A vaga já abre com quem espera.' },
  { de: 19.3, ate: 22.5, f: 'Chegou? Um toque.' },
  { de: 22.9, ate: 26.1, f: 'Pagou ali mesmo.' },
  { de: 26.5, ate: 28.5, f: 'A médica lê antes de ele entrar.' },
  { de: 28.9, ate: 31.0, f: 'A consulta cabe numa folha.' },
  { de: 31.3, ate: 34.2, f: 'A Silvea sugere. Você aprova.' },
  { de: 34.7, ate: 38.1, f: 'E o corpo mostra onde dói.' },
  { de: 38.45, ate: 42.9, f: 'A receita sai assinada.' },
  { de: 43.3, ate: 48.0, f: 'Errou?' },
  { de: 48.1, ate: 52.85, y: 190, t: 170, f: 'Desfaz.' },
  { de: 53.35, ate: 55.1, f: 'Até o dinheiro volta.' },
  { de: 56, ate: 60.4, f: 'E o dia fecha.' },
];
for (const x of FRASES) {
  x.y ??= 62; x.t ??= 84;
  x.e = document.createElement('p'); x.e.className = 'frase'; x.e.style.cssText = `top:${x.y}px;font-size:${x.t}px`;
  x.e.append(...x.f.split(/(?<= )/).map((p) => { const s = document.createElement('span'); s.textContent = p; return s; }));
  $('frases').append(x.e);
}
const CREDITO = [
  { de: 5.6, ate: 9.4, f: 'Pessoas e números de exemplo' },
  { de: 34.8, ate: 38.0, f: 'Corpo em 3D: BodyParts3D, © DBCLS, CC BY-SA 2.1 JP' },
  { de: 63, ate: 99, f: 'Pessoas e números de exemplo. Corpo em 3D: BodyParts3D, © DBCLS, CC BY-SA 2.1 JP' },
];

/* ---------- Contas de lugar ---------- */
let linha = { y: 236, k: 1, a: 0, b: 100 };
const px = (p) => (p - linha.a) / (linha.b - linha.a) * 1920;
const parada = (t, v) => { let a = v[0].slice(1); for (const [em, ...r] of v) { const p = macia(trecho(t, em, em + 0.7)); a = a.map((x, i) => entre(x, r[i], em === v[0][0] ? 1 : p)); } return a; };
function caixaDe(c, t) {
  const [x, y, w, h] = parada(t, c.caixa);
  const abre = curva(trecho(t, c.de, c.de + (c.nasce ? 0.9 : 0.85))), fecha = curva(trecho(t, c.ate - 0.32, c.ate + 0.16));
  const p = abre * (1 - fecha);
  // Da grossura de um traço à janela inteira, e de volta ao mesmo traço.
  const tx = px(c.x), tw = c.nasce ? 1920 : 140;
  return { p, x: entre(c.nasce ? 0 : tx, x, p), y: entre(linha.y, y, p), w: entre(tw, w, p), h: entre(5, h, p), W: w, H: h };
}
function lente(c, t, J) {
  if (c.puro) { const z = J.W / c.lw; return { z, ox: 0, oy: 0 }; }
  let [, cx, cy, cw] = c.olha[0];
  c.olha.forEach(([em, x, y, w, d = 1.2], i) => { if (i) { const p = macia(trecho(t, em, em + d)); cx = entre(cx, x, p); cy = entre(cy, y, p); cw = entre(cw, w, p); } });
  // Um respiro de quem segura a câmera.
  cw *= 1 - 0.03 * trecho(t, c.de, c.ate);
  const vis = Math.min(J.H, 1080 - 276), z = J.W / cw;
  const ox = Math.min(0, Math.max(J.W - LARG * z, J.W / 2 - cx * z)), oy = Math.min(0, Math.max(J.H - ALT * z, vis / 2 - cy * z));
  return { z, ox: ox - (J.W - J.w) / 2, oy };
}

/* ---------- O quadro ---------- */
function quadro(t) {
  linha = { y: anda(t, PE), k: anda(t, GROSSO), ...(() => { const [a, b] = [VE.map(([e, x, , d]) => [e, x, d]), VE.map(([e, , x, d]) => [e, x, d])]; return { a: anda(t, a), b: anda(t, b) }; })() };
  const fim = curva(trecho(t, 60.7, 61.8));
  const minuto = anda(t, MIN), aqui = (minuto - 480) / 6;
  const toques = [];

  // Traços
  // O primeiro quadro já é o filme: frase e dia inteiros. Uma onda passa pelos horários com o piano.
  const onda = (d) => Math.sin(Math.PI * trecho(t, 0.15 + d.x / 100 * 1.8, 0.7 + d.x / 100 * 1.8)) * -20;
  const susto = t > 2.4 && t < 4.6 ? 1 : 0;
  for (const d of TRACOS) {
    let o = 1, dx = 0, dy = onda(d), g = 0, w = d.w;
    if (susto) {
      // O telefone toca: cada horário sai do lugar, e volta quando a linha assenta.
      const bate = curva(trecho(t, 2.4 + acaso(d.i) * 0.1, 2.9 + acaso(d.i) * 0.2)), volta = curva(trecho(t, 3.4 + acaso(d.i, 3) * 0.25, 4.3 + acaso(d.i, 3) * 0.25));
      const f = bate * (1 - volta), treme = Math.sin(t * 60 + d.i) * 5 * (trecho(t, 2.4, 2.5) - trecho(t, 2.75, 3)) + Math.sin(t * 60 + d.i * 2) * 4 * (trecho(t, 3.0, 3.08) - trecho(t, 3.25, 3.4));
      dx = (acaso(d.i, 1) - 0.5) * 340 * f + treme + Math.sin(t * 3 + d.i * 2) * 16 * f; dy = ((acaso(d.i, 2) - 0.35) * 300 + Math.cos(t * 2.6 + d.i) * 14) * f; g = (acaso(d.i, 4) - 0.5) * 50 * f;
    }
    if (d === selma) o *= 1 - curva(trecho(t, 12.8, 13.5));
    if (d === odete) o = curva(trecho(t, 17.45, 18.2));
    const passou = trecho(aqui, d.x + d.w - 1, d.x + d.w + 1);
    const forte = d === angela && t > 48.4 && t < 53.2 ? 1 : 0;
    const X = px(d.x), W = px(d.x + w) - X - 4, K = linha.k;
    let h = 7 * K, y = linha.y - (9 + d.f * 13) * K - h;
    // No fim, todos correm para o agora.
    const vai = curva(trecho(t, 60.6 + acaso(d.i) * 0.3, 61.5 + acaso(d.i) * 0.3));
    const xf = entre(X, 960, vai), wf = entre(W, 0, vai);
    d.e.style.cssText = `left:${xf + dx}px;top:${entre(y, linha.y - 6, vai) + dy}px;width:${Math.max(0, wf) * (d === selma || d === odete ? o : 1)}px;height:${h}px;background:${d.c};opacity:${Math.min(1, o * 3) * (1 - 0.68 * passou * (1 - forte)) * (vai < 1 ? 1 : 0)};transform:rotate(${g}deg)`;
  }

  // Nível e relógio
  const some = trecho(t, 61.4, 61.7);
  const surge = curva(trecho(t, 3.7, 4.3));
  const xa = entre(px(aqui), 960, fim);
  $('nivel').style.cssText = `top:${linha.y - 5 * linha.k / 2}px;height:${5 * linha.k}px;left:${entre(0, 960, fim)}px;width:${Math.max(0, xa - entre(0, 960, fim))}px;opacity:${t > 3.7 ? 1 - some : 0}`;
  $('trilho').style.cssText = `top:${linha.y - 1}px;transform:scaleX(${1 - fim})`;
  const hh = `${String(Math.floor(minuto / 60)).padStart(2, '0')}:${String(Math.floor(minuto % 60)).padStart(2, '0')}`;
  const vira = curva(trecho(t, 61.3, 61.9));
  const [aw, ah] = [entre(92, 60, vira) * entre(1, 1.5, (linha.k - 1) / 2.6 * (1 - fim)), entre(36, 60, vira) * entre(1, 1.5, (linha.k - 1) / 2.6 * (1 - fim))];
  const ax = Math.min(1920 - aw / 2 - 8, Math.max(aw / 2 + 8, xa));
  $('agora').textContent = vira > 0.2 ? '' : hh;
  $('agora').style.cssText = `left:${ax - aw / 2}px;top:${entre(linha.y - ah, 470 - ah / 2, vira)}px;width:${aw}px;height:${ah}px;line-height:${ah}px;font-size:${ah * 0.66}px;border-radius:${entre(8, 40, vira)}px ${entre(8, 40, vira)}px ${entre(0, 40, vira)}px ${entre(0, 40, vira)}px;transform:scale(${surge}) ;transform-origin:50% 100%;opacity:${t > 61.95 ? 0 : 1}`;

  // Janelas
  for (const c of CENAS) {
    const vivo = t >= c.de && t < c.ate + 0.16;
    c.e.style.visibility = vivo ? 'visible' : 'hidden';
    if (!vivo) { for (const m of c.muda) for (const i of m.e) i.style.visibility = 'hidden'; c.onda.style.opacity = 0; continue; }
    const J = caixaDe(c, t), v = lente(c, t, J);
    const raio = entre(3, c.fone ? 54 : 26, Math.min(1, J.p * 1.6));
    const borda = c.fone ? `0 0 0 ${11 * J.p}px #10201a, 0 40px 90px -30px #10201a66` : `0 0 0 1.5px #d6ddd8, 0 34px 90px -40px #10201a55`;
    c.e.style.cssText = `visibility:visible;left:${J.x}px;top:${J.y}px;width:${J.w}px;height:${J.h}px;border-radius:${raio}px;box-shadow:${borda}`;
    const zz = c.puro ? J.w / c.lw : v.z;
    c.dentro.style.transform = `translate(${v.ox}px,${v.oy}px) scale(${zz})`;
    c.tinge.style.background = c.cor ?? (TRACOS.find((d) => Math.abs(d.x - c.x) < 0.1) ?? TRACOS[0]).c;
    c.tinge.style.opacity = c.nasce ? 0 : 1 - macia(trecho(J.p, 0.1, 0.5));
    c.onda.style.opacity = 0;
    c.muda.forEach((m, k) => {
      const prox = c.muda[k + 1];
      const on = t >= m.em && !(prox && t > prox.em + (prox.ponto ? 0.75 : 0));
      let q = 0;
      if (m.rolo) { const d = t - m.em, v = R[m.rolo]; while (q + 1 < v.length && v[q + 1] <= d) q++; }
      m.e.forEach((i, j) => { i.style.visibility = on && j === q ? 'visible' : 'hidden'; i.style.clipPath = 'none'; });
      if (on && m.ponto) {
        const p = macia(trecho(t, m.em, m.em + 0.7)) ** 1.25, r = p * 1500;
        if (p < 1) {
          m.e[q].style.clipPath = `circle(${r}px at ${m.ponto[0]}px ${m.ponto[1]}px)`;
          c.onda.style.cssText = `left:${m.ponto[0] - r}px;top:${m.ponto[1] - r}px;width:${2 * r}px;height:${2 * r}px;opacity:${0.5 * (1 - p)};border-width:${3 / zz * 1.6}px`;
        }
      }
    });
    for (const q of c.toques ?? []) if (t > q.em - 1 && t < q.em + 0.5) { const [x, y] = meio(q.l); toques.push({ ...q, fone: c.fone, X: J.x + (c.fone ? 0 : v.ox) + x * zz, Y: J.y + (c.fone ? 0 : v.oy) + y * zz }); }
  }

  // Os traços caem e viram os cartões da agenda.
  const A = CENAS[0], cai = t >= 4.8 && t < 7.4;
  $('cartas').style.display = cai ? 'block' : 'none';
  if (cai) {
    const J = caixaDe(A, t), v = lente(A, t, J);
    CARTAS.forEach((c, i) => {
      const at = 4.85 + c.traco.x / 100 * 0.9 + c.f * 0.05, p = curva(trecho(t, at, at + 0.95));
      const X = J.x + v.ox + c.x * v.z, Y = J.y + v.oy + c.y * v.z, W = c.w * v.z, H = c.h * v.z;
      const x0 = px(c.traco.x), w0 = px(c.traco.x + c.traco.w) - x0 - 4, y0 = linha.y - 9 - c.traco.f * 13 - 7;
      const sai = macia(trecho(t, at + 0.55, at + 1.05)), dentro = Y > 276 - 40 && J.p > 0.02;
      c.tapa.style.cssText = `left:${X - 3}px;top:${Y - 3}px;width:${W + 6}px;height:${H + 6}px;background:#fff;opacity:${p < 0.98 && dentro ? 1 : 0};clip-path:inset(${Math.max(0, J.y - Y + 3)}px 0 ${Math.max(0, Y + H + 3 - J.y - J.h)}px 0)`;
      c.e.style.cssText = `left:${entre(x0, X, p)}px;top:${entre(y0, Y, p)}px;width:${entre(w0, W, p)}px;height:${entre(7, H, p)}px;border-radius:${entre(4, 14, p)}px;background:${c.traco.c};opacity:${t >= at ? (1 - sai) : 0}`;
    });
  }

  // Papéis: saem da linha, como de uma fenda.
  const P = t - 38.4;
  $('papeis').style.display = P > 0 && P < 5 ? 'block' : 'none';
  if (P > 0 && P < 5) for (const { e, i, w, g, n } of PAPEIS) {
    const desce = curva(trecho(P, i * 0.3, i * 0.3 + 1.3)), sobe = trecho(P, 4.35 + (2 - i) * 0.05, 4.8) ** 2;
    if (n === 'receita') {
      const z = entre(2.35, 2.72, macia(trecho(P, 1.2, 4.4))), H = CORTE * z;
      e.style.transformOrigin = '0 0';
      e.style.transform = `translate(${960 - 320 * z}px,${842 - H * (2 - desce) - sobe * (H + 60)}px) scale(${z})`;
    } else {
      const H = w * 1.414;
      e.style.transform = `translate(0px,${entre(-H - 80, 70 + i * 26, desce) - sobe * (H + 200)}px) rotate(${g * desce}deg)`;
    }
  }

  // Bandeiras do desfazer: o que aconteceu, em pé na linha, e dobrando quando o agora volta por cima.
  for (const b of BANDEIRAS) {
    const p = curva(trecho(t, 48.6 + (b.min - 648) * 0.012, 49.2 + (b.min - 648) * 0.012)), s = curva(trecho(t, b.some, b.some + 0.45));
    b.e.style.opacity = t > 48.4 && t < 53.2 ? Math.min(1, p * 2) * (1 - trecho(s, 0.75, 1)) : 0;
    b.e.style.left = `${px((b.min - 480) / 6)}px`; b.e.style.top = `${linha.y - 5 - 92 - 116}px`;
    b.e.style.transform = `translateY(${(1 - p) * 90}px) scale(${1 - 0.6 * s},${p * (1 - s)}) `;
    b.e.style.transformOrigin = '0 calc(100% + 92px)';
  }

  // Mão e dedo
  $('mao').style.opacity = $('dedo').style.opacity = 0;
  toques.sort((a, b) => a.em - b.em);
  const q = toques.find((x) => t <= x.em + 0.32);
  if (q) {
    const antes = Math.max(q.em - 0.75, 0), p = curva(trecho(t, antes, q.em - 0.1)), some = 1 - trecho(t, q.em + 0.12, q.em + 0.32), chega = trecho(t, antes, antes + 0.15);
    const aperta = 1 - 0.2 * Math.sin(Math.PI * trecho(t, q.em - 0.1, q.em + 0.14));
    const [x, y] = [entre(q.X + (q.fone ? 90 : 230), q.X, p), entre(q.Y + (q.fone ? 200 : 170), q.Y, p)];
    const e = q.fone ? $('dedo') : $('mao');
    e.style.opacity = chega * some; e.style.transform = `translate(${x}px,${y}px) scale(${aperta * (q.fone ? 1 : 1.4)})`;
  }

  // Assinatura
  const g = $('gota'), n = curva(trecho(t, 61.85, 62.7)), Gy = entre(470, 380, curva(trecho(t, 62.1, 63.1)));
  g.style.opacity = t >= 61.9 ? 1 : 0;
  g.style.transform = `translate(860px,${Gy - 100}px) rotate(${(1 - n) * -140}deg) scale(${entre(0.32, 1.35, n)})`;
  $('canal').style.strokeDashoffset = 1 - curva(trecho(t, 62.2, 63.3));
  for (const [id, a, y] of [['nome', 62.6, 585], ['lema', 63.2, 780]]) { const p = curva(trecho(t, a, a + 0.9)); $(id).style.cssText = `top:${y}px;opacity:${Math.min(1, p * 1.5)};transform:translateY(${(1 - p) * 46}px)`; }

  // Frases: sobem de trás da linha, palavra por palavra, e afundam nela.
  $('frases').style.height = `${linha.y - 40 * linha.k}px`;
  for (const x of FRASES) {
    const on = t >= x.de && t <= x.ate + 0.3;
    x.e.style.visibility = on ? 'visible' : 'hidden';
    if (on) [...x.e.children].forEach((s, i) => {
      const p = curva(trecho(t, x.de + i * 0.06, x.de + i * 0.06 + 0.7)), sai = trecho(t, x.ate - 0.05 + i * 0.02, x.ate + 0.25) ** 2;
      s.style.opacity = Math.min(1, p * 2) * (1 - sai); s.style.transform = `translateY(${(1 - p) * x.t * 1.2 + sai * x.t * 0.9}px)`;
    });
  }
  const cr = CREDITO.find((x) => t >= x.de && t <= x.ate);
  $('credito').style.opacity = cr ? Math.min(trecho(t, cr.de, cr.de + 0.3), 1 - trecho(t, cr.ate - 0.3, cr.ate)) : 0;
  if (cr) {
    const fim = cr.de > 60;
    $('credito').textContent = cr.f;
    $('credito').style.cssText += fim ? ';left:0;right:0;top:auto;bottom:44px;text-align:center' : ';left:auto;right:96px;top:102px;bottom:auto';
  }
}

window.quadro = quadro;
window.DURA = DURA;
window.pronto = Promise.all([document.fonts.load('650 60px Inter'), document.fonts.load('500 40px Inter'), ...[...document.images].map((i) => i.decode().catch(() => console.error('sem foto', i.src)))]).then(() => quadro(0));
if (!location.hash) {
  const ajusta = () => ($('palco').style.transform = `scale(${Math.min(innerWidth / 1920, innerHeight / 1080)})`);
  ajusta(); addEventListener('resize', ajusta);
  window.pronto.then(() => { const z = performance.now(); const passo = (n) => { quadro(((n - z) / 1000) % DURA); requestAnimationFrame(passo); }; requestAnimationFrame(passo); });
}
