/* O filme da Silvea. Tudo é função do tempo: quadro(t) põe cada coisa no lugar, e por isso qualquer instante pode ser visto sozinho.
   O compasso tem 2,4 s (100 batidas por minuto) e os cortes caem nele, como em som.py.
   As cenas em 3D vêm prontas de cena3d.py (quadros-3d/), as telas vêm do sistema de verdade por telas.js. */
const EM_PE = location.search.includes('em-pe');
const [W, H] = EM_PE ? [1080, 1920] : [1920, 1080];
const DURA = 50.4, B = 0.6;
const vale = (deitado, em_pe) => (EM_PE ? em_pe : deitado);
Object.assign($('palco').style, { width: W + 'px', height: H + 'px' });

/* ---------- As cenas em 3D ---------- */
// x e y: quanto a imagem anda do meio. z: largura dela na tela. Fora da imagem é preto, como dentro.
const TRES = [
  { n: 'circulo', de: 0, ate: 8.4, x: vale(410, 0), y: vale(0, 200), z: vale(1920, 2280) },
  { n: 'junto', de: 8.4, ate: 12.6, x: 0, y: 0, z: vale(1920, 2060) },
  { n: 'corpo', de: 26.4, ate: 31.2, x: vale(-330, 60), y: vale(0, 200), z: vale(1920, 2360), pe: vale(0, 20) },
  { n: 'boca', de: 31.2, ate: 33.6, x: vale(340, 0), y: vale(-20, 175), z: vale(1880, 2320) },
  { n: 'entrega', de: 33.6, ate: 36, x: vale(375, -15), y: vale(0, 260), z: vale(1920, 1720) },
  { n: 'derrama', de: 38.4, ate: 43.2, x: 0, y: vale(0, 160), z: vale(1920, 1800) },
  { n: 'marca', de: 43.2, ate: 50.4, x: 0, y: vale(-125, -180), z: vale(1660, 2100), vem: vale(2050, 3420) },
];
const QUADROS = { circulo: 252, junto: 108, corpo: 144, boca: 72, entrega: 72, derrama: 144, marca: 216 };
const tela3d = $('tres'), pinta = tela3d.getContext('2d');
pinta.imageSmoothingQuality = 'high';
let naTela = '';
async function tres(t) {
  let c = TRES.find((x) => t >= x.de - 1e-6 && t < x.ate - 1e-6);
  tela3d.style.visibility = c ? 'visible' : 'hidden';
  if (!c) return;
  // As metades vêm de fora do quadro: a imagem começa maior que a tela, para nada aparecer cortado.
  if (c.vem) { const p = curva(trecho(t, c.de, c.de + 1.6)); c = { ...c, z: entre(c.vem, c.z, p), y: c.y * p }; }
  const f = Math.min(QUADROS[c.n] - 1, Math.max(0, Math.round((t - c.de) * 30)));
  const nome = `quadros-3d/${c.n}-${String(f).padStart(4, '0')}.png`;
  const alt = c.z * 9 / 16;
  // As beiradas somem no preto, para a imagem deslocada não mostrar corte.
  const some = (lado, tam) => (lado > 1 ? Math.min(12, lado / tam * 30) : 0);
  const [e, d, a, b] = [some((W - c.z) / 2 + c.x, c.z), some((W - c.z) / 2 - c.x, c.z), some((H - alt) / 2 + c.y, alt), c.pe ?? some((H - alt) / 2 - c.y, alt)];
  tela3d.style.cssText += `;left:${(W - c.z) / 2 + c.x}px;top:${(H - alt) / 2 + c.y}px;width:${c.z}px;height:${alt}px;-webkit-mask-image:linear-gradient(90deg,transparent,#000 ${e}%,#000 ${100 - d}%,transparent),linear-gradient(transparent,#000 ${a}%,#000 ${100 - b}%,transparent);-webkit-mask-composite:source-in`;
  if (nome === naTela) return;
  const i = new Image();
  i.src = nome;
  try { await i.decode(); pinta.drawImage(i, 0, 0, 1440, 810); naTela = nome; } catch { if (location.hash) console.error('sem quadro', nome); }
}

/* ---------- As telas ---------- */
const falas = Array.from({ length: L.falas + 1 }, (_, i) => 'fala' + i);
const D = { hoje: 12, vazia: 16.2, sugere: 24 };
// A doutora dita a primeira frase (a vírgula conta) com a voz dela (voz.py); o resto corre, como o tempo que passa.
const DITA = [0.32, 0.48, 0.8, 1.36, 1.52, 1.84, 2.6, 2.7, 3.2, 3.32, 3.75].map((x) => 17.95 + x), PALAVRAS = falas.slice(1).map((_, k) => DITA[k] ?? 22.3 + (k - 11) * 0.054);
const TROCA = [{ em: D.hoje, i: 'hoje' }, { em: D.vazia, i: 'vazia', de: 'continuar' }, { em: 17.1, i: 'fala0' }, ...falas.slice(1).map((i, k) => ({ em: PALAVRAS[k], i })), { em: D.sugere, i: 'sugere' }];
// Caixa da janela: [tempo, x, y, largura, altura, duração]. Olho da câmera na tela: [tempo, centro x, centro y, largura vista, duração].
const CAIXA = vale(
  [[12, 640, 150, 1360, 850], [16.2, 130, 390, 1660, 800, 1.0], [24, 850, 190, 1260, 1000, .9]],
  [[12, 60, 620, 1240, 1100], [16.2, 60, 620, 960, 1100, 1.0], [24, 60, 760, 960, 1000, .9]]);
const OLHO = vale(
  [[12, 640, 400, 1100], [13.3, 600, 330, 830, 1.6], [16.2, 590, 370, 800, 1.1], [17.6, 545, 335, 690, 4], [24, 720, 330, 470, 1.2], [25.2, 755, 310, 390, 1]],
  [[12, 640, 440, 900], [13.3, 610, 400, 740, 1.6], [16.2, 560, 480, 640, 1.1], [17.6, 545, 430, 620, 4], [24, 720, 385, 400, 1.2], [25.2, 740, 370, 360, 1]]);
const jan = el('janela', $('telas')), dentro = el('tela', jan), onda = el('onda', dentro);
for (const m of TROCA) { m.e = pega(m.i).cloneNode(); dentro.insertBefore(m.e, onda); m.ponto = m.de ? L[m.de] : null; }
const anda2 = (t, v, k, d0) => v.reduce((a, r) => { const d = r[k] ?? d0; return a === null ? r.slice(1, k) : a.map((x, i) => entre(x, r[i + 1], macia(trecho(t, r[0], r[0] + d)))); }, null);
const TOQUES = [{ em: 16.2, l: 'continuar' }, { em: 25.8, l: 'marcar' }];
let olho = null;
function telas(t) {
  const vivo = t >= 11.98 && t < 26.4 - 1e-6;
  jan.style.visibility = vivo ? 'visible' : 'hidden';
  if (!vivo) { for (const m of TROCA) m.e.style.visibility = 'hidden'; onda.style.opacity = 0; olho = null; return; }
  const [x, y, w, h] = anda2(t, CAIXA, 5, 1), [cx, cy, cw] = anda2(t, OLHO, 4, 1);
  const respira = 1 - 0.025 * trecho(t, 12, 26.4), z = w / (cw * respira);
  const ox = Math.min(0, Math.max(w - 1360 * z, w / 2 - cx * z)), oy = Math.min(0, Math.max(h - 850 * z, h / 2 - cy * z));
  // Entra de lado, no espaço, e só fica de frente quando a pessoa toca.
  const p = curva(trecho(t, 12.05, 13.5)), q = macia(trecho(t, 16.1, 17)), r2 = Math.sin(macia(trecho(t, 23.9, 25)) * Math.PI);
  const ry = entre(entre(-46, -13, p), 0, q) + r2 * 9, rx = entre(entre(26, 5, p), 0, q);
  jan.style.cssText = `visibility:visible;left:${x}px;top:${y}px;width:${w}px;height:${h}px;opacity:${trecho(t, 12.05, 12.25)};transform:perspective(2400px) translate3d(${(1 - p) * 420}px,${(1 - p) * 240}px,${(1 - p) * -900}px) rotateX(${rx}deg) rotateY(${ry}deg)`;
  dentro.style.transform = `translate(${ox}px,${oy}px) scale(${z})`;
  olho = { x: x + ox, y: y + oy, z };
  onda.style.opacity = 0;
  TROCA.forEach((m, k) => {
    const prox = TROCA[k + 1], on = t >= m.em - 1e-6 && !(prox && t >= prox.em + (prox.ponto ? 0.7 : 0) - 1e-6);
    m.e.style.visibility = on ? 'visible' : 'hidden';
    m.e.style.clipPath = 'none';
    if (!on || !m.ponto) return;
    const p = macia(trecho(t, m.em, m.em + 0.7)) ** 1.25, r = p * 1500;
    if (p >= 1) return;
    m.e.style.clipPath = `circle(${r}px at ${m.ponto[0]}px ${m.ponto[1]}px)`;
    onda.style.cssText = `left:${m.ponto[0] - r}px;top:${m.ponto[1] - r}px;width:${2 * r}px;height:${2 * r}px;opacity:${0.7 * (1 - p)}`;
  });
}

/* ---------- As áreas, uma por batida ---------- */
const AREAS = [['agenda', 340, 900], ['caixa', 330, 860], ['estoque', 330, 800], ['direcao', 340, 860]].map(([n, cy, cw], i) => {
  const e = el('janela', $('telas')), d = el('tela', e), f = pega('area-' + n).cloneNode();
  f.style.visibility = 'inherit'; d.append(f);
  return { e, d, i, cy, cw, de: 36 + i * B };
});
function areas(t) {
  const [x, y, w, h] = vale([760, 170, 1240, 800], [60, 700, 960, 1000]);
  for (const a of AREAS) {
    const vivo = t >= a.de - 0.02 && t < 38.4 - 1e-6;
    a.e.style.visibility = vivo ? 'visible' : 'hidden';
    if (!vivo) continue;
    // Cada tela chega por cima da anterior, e as de baixo recuam.
    const p = curva(trecho(t, a.de, a.de + 0.55)), atras = AREAS.filter((b) => b.i > a.i).reduce((s, b) => s + curva(trecho(t, b.de, b.de + 0.55)), 0);
    const cw = vale(a.cw, a.cw * 0.68), z = w / cw, vai = trecho(t, a.de, 38.4) * 14;
    a.e.style.cssText = `visibility:visible;left:${x}px;top:${y}px;width:${w}px;height:${h}px;opacity:${Math.min(1, p * 3)};transform:perspective(2400px) translate3d(${(1 - p) * vale(900, 300) - atras * vale(46, 0)}px,${(1 - p) * vale(60, 900) - atras * 38}px,${-atras * 190}px) rotateY(${entre(-52, -12, p)}deg) rotateX(${entre(10, 4, p)}deg)`;
    a.d.style.transform = `translate(${-236 * z - vai}px,${Math.min(0, h / 2 - a.cy * z)}px) scale(${z})`;
  }
}

/* ---------- As frases ---------- */
// Cada palavra entra na sua vez, sai do borrão e assenta. f: palavras com o tempo de cada uma.
const [E1, Y1, Y2] = vale([130, 400, 505], [0, 250, 350]);
const branca = '#fff', tinta = '#17181a';
const lado = (o) => ({ x: vale(130, 0), al: vale('left', 'center'), t: vale(150, 150), ...o });
const COISAS = [[1.2, 2.4, 'a hora.'], [2.4, 3.6, 'o telefone.'], [3.6, 4.8, 'a consulta.'], [4.8, 5.4, 'a campainha.'], [5.4, 6, 'o carimbo.'], [6, 6.6, 'o recibo.'], [6.6, 7.2, 'o caixa.'], [7.2, 8.4, 'o café frio.']];
const FRASES = [
  lado({ de: 0.3, ate: 8.4, y: Y1, t: vale(72, 78), cor: '#8d8f93', f: [[0.3, 'A '], [0.45, 'clínica '], [0.75, 'é']] }),
  ...COISAS.map(([de, ate, f]) => lado({ de, ate, y: Y2, t: vale(122, 150), cor: branca, seca: 1, f: f.split(/(?<= )/).map((p, i) => [de + i * 0.07, p]) })),
  { de: 8.55, ate: 9.95, x: vale(566, 0), al: vale('left', 'center'), y: vale(500, 880), t: 132, cor: branca, f: [[8.55, 'Tudo '], [8.85, 'isso']] },
  { de: 10.75, ate: 11.95, x: 0, al: 'center', y: vale(850, 1330), t: vale(120, 124), cor: branca, f: [[10.75, 'cabe '], [10.95, 'numa '], [11.15, 'gota.']], risca: [11.4, 2] },
  lado({ de: 12.75, ate: 16.1, y: vale(400, 190), t: vale(128, 160), cor: tinta, f: [[12.75, 'Seu '], [12.95, 'dia,']] }),
  lado({ de: 13.65, ate: 16.1, y: vale(540, 360), t: vale(128, 160), cor: tinta, f: [[13.65, 'pronto.']], risca: [14.2, 0] }),
  { de: 16.95, ate: 21.95, x: 0, al: 'center', y: vale(110, 260), t: vale(150, 160), cor: tinta, f: [[16.95, 'Você '], [17.2, 'fala.']] },
  { de: 22.15, ate: 23.9, x: 0, al: 'center', y: vale(110, 260), t: vale(150, 128), cor: tinta, f: [[22.15, 'A '], [22.25, 'Silvea '], [22.55, 'escreve.']], risca: [22.95, 2] },
  lado({ de: 24.45, ate: 26.18, y: vale(400, 230), t: vale(116, 140), cor: tinta, f: [[24.45, 'Ela '], [24.55, 'sugere.']] }),
  lado({ de: 25.25, ate: 26.18, y: vale(530, 390), t: vale(116, 140), cor: tinta, f: [[25.25, 'Você '], [25.45, 'decide.']], risca: [25.6, 1] }),
  { de: 26.9, ate: 31.1, x: vale(1240, 0), al: vale('left', 'center'), y: vale(390, 210), t: vale(76, 84), cor: '#b9babd', f: [[26.9, 'O '], [27, 'corpo '], [27.2, 'mostra']] },
  { de: 28.2, ate: 31.1, x: vale(1240, 0), al: vale('left', 'center'), y: vale(490, 315), t: vale(136, 170), cor: branca, f: [[28.2, 'onde '], [28.45, 'dói.']], risca: [28.8, 1] },
  lado({ de: 31.4, ate: 33.55, y: vale(410, 210), t: vale(140, 170), cor: branca, f: [[31.4, 'Dente ']] }),
  lado({ de: 31.8, ate: 33.55, y: vale(555, 390), t: vale(140, 170), cor: branca, f: [[31.8, 'por '], [32, 'dente.']], risca: [32.4, 1] }),
  lado({ de: 33.7, ate: 35.95, y: vale(330, 190), t: vale(100, 130), cor: branca, f: [[33.7, 'Papel '], [33.9, 'pronto.']] }),
  lado({ de: 34.65, ate: 35.95, y: vale(480, 340), t: vale(100, 130), cor: branca, f: [[34.65, 'Paciente ']] }),
  lado({ de: 34.8, ate: 35.95, y: vale(600, 480), t: vale(100, 130), cor: branca, f: [[34.8, 'avisado.']], risca: [35.1, 0] }),
  lado({ de: 36, ate: 38.4, y: Y1, t: vale(72, 78), cor: '#6c6e72', seca: 1, f: [[36, 'A Silvea é']] }),
  ...['a agenda.', 'o caixa.', 'o estoque.', 'a direção.'].map((f, i) => lado({ de: 36 + i * B, ate: 36.6 + i * B, y: Y2, t: vale(132, 150), cor: tinta, seca: 1, f: f.split(/(?<= )/).map((p, k) => [36 + i * B + k * 0.07, p]) })),
  { de: 39, ate: 40.95, x: vale(130, 0), al: vale('left', 'center'), y: vale(84, 330), t: vale(132, 200), cor: branca, f: [[39, 'Errou?']] },
  { de: 41.1, ate: 43.05, x: vale(130, 0), al: vale('left', 'center'), y: vale(84, 330), t: vale(132, 200), cor: branca, f: [[41.1, 'Desfaz.']], risca: [41.7, 0] },
];
for (const x of FRASES) {
  x.e = document.createElement('p'); x.e.className = 'frase';
  x.e.style.cssText = `font-size:${x.t}px;top:${x.y}px;color:${x.cor};text-align:${x.al};${x.al === 'center' ? 'left:0;width:' + W + 'px' : 'left:' + x.x + 'px'}`;
  x.s = x.f.map(([em, p]) => { const s = document.createElement('span'); s.textContent = p; s.em = em; x.e.append(s); return s; });
  $('frases').append(x.e);
  // O risco âmbar é o mesmo que a tela põe debaixo da frase que ela entendeu.
  if (x.risca) { const v = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); v.setAttribute('class', 'risco'); v.innerHTML = '<path pathLength="1"/>'; $('frases').append(v); x.v = v; }
}
function medeRiscos() {
  for (const x of FRASES) if (x.v) {
    const s = x.s[x.risca[1]], r = [s.offsetLeft + x.e.offsetLeft, s.offsetTop + x.e.offsetTop, s.offsetWidth, s.offsetHeight];
    const w = r[2] - (s.textContent.endsWith(' ') ? x.t * 0.2 : 0);
    x.v.style.cssText = `left:${r[0]}px;top:${r[1] + r[3] * (/[pçgq]/.test(s.textContent) ? 1.1 : 1)}px;width:${w}px;height:30px`;
    const p = x.v.firstChild, g = x.t / 17;
    p.setAttribute('d', `M${g} ${g * 1.5}C${w * 0.3} ${g * 0.5} ${w * 0.62} ${g * 0.6} ${w - g} ${g * 1.1}`);
    p.style.strokeWidth = g;
  }
}
function frases(t) {
  for (const x of FRASES) {
    const on = t >= x.de - 1e-6 && t < x.ate - 1e-6;
    x.e.style.visibility = on ? 'visible' : 'hidden';
    if (x.v) x.v.style.visibility = on && t >= x.risca[0] ? 'visible' : 'hidden';
    if (!on) continue;
    const sai = x.seca ? 0 : trecho(t, x.ate - 0.22, x.ate) ** 2;
    for (const s of x.s) {
      const p = curva(trecho(t, s.em - (x.seca ? 0.04 : 0), s.em + (x.seca ? 0.3 : 0.6)));
      s.style.opacity = Math.min(1, p * 1.6) * (1 - sai);
      s.style.filter = p < 0.98 || sai ? `blur(${(1 - p) * x.t * 0.12 + sai * x.t * 0.14}px)` : 'none';
      s.style.transform = `translate(${(1 - p) * x.t * 0.32}px,${(1 - p) * x.t * (x.seca ? 0.32 : 0.1) - sai * x.t * 0.12}px) scale(${1 + (1 - p) * 0.08})`;
    }
    if (x.v) { x.v.firstChild.style.strokeDashoffset = 1 - macia(trecho(t, x.risca[0], x.risca[0] + 0.42)); x.v.style.opacity = 1 - sai; }
  }
}

/* ---------- O quadro ---------- */
const BARRAS = Array.from({ length: 34 }, () => el('', $('voz')).appendChild(document.createElement('i')));
async function quadro(t) {
  const claro = (t >= 12.0 && t < 26.4 - 1e-6) || (t >= 36 - 1e-6 && t < 38.4 - 1e-6);
  $('claro').style.visibility = claro ? 'visible' : 'hidden';
  telas(t); areas(t); frases(t);

  // A gota se abre e vira a tela; no toque, a tela se fecha num ponto e vira o corpo.
  const abre = trecho(t, 11.55, 12.15) ** 2.6, limpa = curva(trecho(t, 12.0, 12.75));
  const g = $('gota');
  g.style.visibility = t >= 11.55 && t < 12.0 ? 'visible' : 'hidden';
  g.style.cssText += `;left:${W / 2 - 200}px;top:${H / 2 - 200}px;transform:scale(${entre(0.97, vale(17, 24), abre)});opacity:${trecho(t, 11.55, 11.7)}`;
  const m = $('mancha');
  if (t >= 12.0 && t < 12.75) {
    // O âmbar escorre para fora do quadro.
    const r = limpa * Math.hypot(W, H) * 0.56;
    m.style.cssText = `inset:0;background:radial-gradient(circle at 50% 50%, transparent ${r}px, #f9b52b ${r + 1.5}px)`;
  } else if (t >= 25.8 && t < 26.4 - 1e-6 && olho) {
    const [x, y] = L.marcar, X = olho.x + (x - 70) * olho.z, Y = olho.y + y * olho.z, r = trecho(t, 26.02, 26.4) ** 2.2 * Math.hypot(W, H) * 1.05, a = curva(trecho(t, 25.8, 26.15)) * 120;
    m.style.cssText = `inset:0;background:radial-gradient(circle at ${X}px ${Y}px, #000 ${r}px, #f9b52b ${r + 1.5}px, #f9b52b ${r + (r ? 22 : 0) + a * 0.12}px, transparent ${r + (r ? 23.5 : 0) + a * 0.12 + 1}px)`;
  } else m.style.cssText = '';

  // A voz: só existe enquanto alguém fala.
  const fala = trecho(t, 17.1, 17.5) * (1 - trecho(t, 23.4, 23.8));
  $('voz').style.cssText = `left:0;width:${W}px;justify-content:center;top:${vale(284, 480)}px;height:90px;visibility:${fala > 0 ? 'visible' : 'hidden'}`;
  BARRAS.forEach((b, i) => {
    const meio = 1 - Math.abs(i - 16.5) / 17, u = Math.abs(Math.sin(t * 9 + i * 0.9) * Math.sin(t * 5.3 + i * 0.37) + 0.35 * Math.sin(t * 17 + i * 2.1));
    b.style.cssText = `display:block;height:${8 + 70 * meio ** 0.8 * u * fala}px;opacity:${fala}`;
  });

  // A mão
  const q = TOQUES.find((x) => t > x.em - 1.0 && t < x.em + 0.4), mao = $('mao');
  mao.style.opacity = 0;
  if (q && olho) {
    const [x, y] = L[q.l], p = curva(trecho(t, q.em - 0.95, q.em - 0.12)), aperta = 1 - 0.22 * Math.sin(Math.PI * trecho(t, q.em - 0.1, q.em + 0.14));
    const [X, Y] = [olho.x + (x + (q.l === 'marcar' ? -55 : 10)) * olho.z, olho.y + (y + 5) * olho.z];
    mao.style.opacity = trecho(t, q.em - 0.95, q.em - 0.75) * (1 - trecho(t, q.em + 0.12, q.em + 0.26));
    mao.style.transform = `translate(${X + (1 - p) * 260}px,${Y + (1 - p) * 300}px) scale(${aperta * 1.2})`;
  }

  // A assinatura
  for (const [id, a, y, tam] of [['nome', 44.7, vale(760, 1190), vale(170, 210)], ['lema', 45.75, vale(945, 1410), vale(46, 50)]]) {
    const p = curva(trecho(t, a, a + 0.9));
    $(id).style.cssText = `top:${y}px;font-size:${tam}px;opacity:${Math.min(1, p * 1.5)};filter:blur(${(1 - p) * 16}px);transform:translateY(${(1 - p) * 50}px)`;
  }
  // O crédito fica do lado da frase, longe do desenho, para se ler.
  const quem = 'Corpo e dentes em 3D: BodyParts3D,<br>© DBCLS, CC BY-SA 2.1 JP', cr = [[26.9, 31.2, quem, 1240], [31.2, 33.55, quem, 130], [47, 60, 'Pessoas e números de exemplo. ' + quem.replace('<br>', ' '), 0]].find((x) => t >= x[0] && t < x[1]);
  $('credito').style.cssText = `bottom:${vale(cr?.[3] ? 64 : 34, 70)}px;padding:0 ${vale(0, 120)}px;font-size:${vale(22, 26)}px;${!EM_PE && cr?.[3] ? `left:${cr[3]}px;text-align:left;` : ''}opacity:${cr ? Math.min(trecho(t, cr[0], cr[0] + 0.3), 1 - trecho(t, cr[1] - 0.2, cr[1])) : 0}`;
  if (cr) $('credito').innerHTML = cr[2];
  await tres(t);
}

window.quadro = quadro;
window.DURA = DURA;
window.pronto = Promise.all([document.fonts.load('620 60px Inter'), document.fonts.load('500 40px Inter'), ...[...document.images].map((i) => i.decode().catch(() => console.error('sem foto', i.src)))]).then(() => { medeRiscos(); return quadro(0); });
if (!location.hash) {
  const ajusta = () => ($('palco').style.transform = `scale(${Math.min(innerWidth / W, innerHeight / H)})`);
  ajusta(); addEventListener('resize', ajusta);
  window.pronto.then(() => { const z = performance.now(); const passo = async (n) => { await quadro(((n - z) / 1000) % DURA); requestAnimationFrame(passo); }; requestAnimationFrame(passo); });
}
