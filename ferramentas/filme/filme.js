/* O filme é uma função do tempo: quadro(t) põe tudo no lugar, sem guardar nada. Por isso ele anda para trás de verdade
   na cena do desfazer, e grava.js tira os quadros em qualquer ordem. Aberto no navegador, toca sozinho. */
const $ = (id) => document.getElementById(id);
const L = window.LUGAR;
// A história para enquanto os documentos passam na frente, e segue de onde parou.
const PAPEL = { em: 31.8, dura: 4.8 };
const DURA = 47 + PAPEL.dura;

// A curva do produto: sai rápido, assenta devagar.
const curva = (() => {
  const f = (a, b, t) => 3 * a * t * (1 - t) ** 2 + 3 * b * t * t * (1 - t) + t ** 3;
  return (x) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let [a, b] = [0, 1];
    for (let i = 0; i < 24; i++) { const m = (a + b) / 2; f(0.22, 0.36, m) < x ? (a = m) : (b = m); }
    return f(1, 1, a);
  };
})();
const macia = (x) => (x = Math.min(1, Math.max(0, x)), x * x * (3 - 2 * x));
const trecho = (t, a, b) => Math.min(1, Math.max(0, (t - a) / (b - a)));
const entre = (a, b, p) => a + (b - a) * p;

/* As telas, na ordem em que aparecem. `cam` diz para onde a câmera olha: centro x, centro y e zoom da tela de 1440 por 960. */
const TELAS = [
  { de: 4.6, img: 'agenda', cam: [[4.6, 720, 360, 1], [5.6, 720, 370, 1], [7.4, 684, 520, 2]] },
  { de: 8.3, img: 'horario', cam: [[8.3, 480, 700, 1.42], [9.8, 480, 716, 1.5]] },
  { de: 10.1, img: 'chegou', cam: [[10.1, 684, 500, 2], [11.1, 684, 520, 2], [12.3, 816, 672, 1.25]] },
  { de: 12.9, img: 'folha0', cam: [[12.9, 628, 440, 1.78], [16.4, 628, 452, 1.9]] },
  { de: 14.0, img: 'folha1' }, { de: 14.8, img: 'folha2' }, { de: 15.6, img: 'folha3' },
  { de: 16.4, img: 'folha4', cam: [[16.4, 628, 452, 1.9], [17.6, 628, 452, 1.9], [18.8, 976, 530, 1.55], [21.6, 990, 530, 1.6]] },
  { de: 21.9, img: 'rascunho', cam: [[21.9, 720, 440, 1.1], [24, 719, 395, 1.4], [27, 719, 420, 1.44]] },
  { de: 27.3, img: 'caixa', cam: [[27.3, 720, 360, 1], [29.2, 816, 296, 1.23], [31.6, 830, 296, 1.23]] },
];
// A mão: chega, toca, some. Posição na tela de 1440 por 960.
const TOQUES = [
  { de: 6.9, em: 8.15, ate: 8.45, x: L.horario[0], y: L.horario[1] },
  { de: 9.0, em: 9.95, ate: 10.25, x: L.chegou[0], y: L.chegou[1] },
];
const FRASES = [
  { de: 0.3, ate: 3.0, y: 470, t: 88, f: 'Na clínica, tudo muda o tempo todo.' },
  { de: 5.2, ate: 9.6, y: 70, t: 62, f: 'Um dia inteiro, numa olhada.' },
  { de: 10.2, ate: 12.6, y: 70, t: 62, f: 'Chegou? Um toque.' },
  { de: 13.2, ate: 17.7, y: 70, t: 62, f: 'A consulta cabe numa folha.' },
  { de: 18.2, ate: 21.6, y: 70, t: 62, f: 'E mostra onde dói.' },
  { de: 22.1, ate: 26.9, y: 70, t: 62, f: 'A IA sugere. Você vê de onde veio e decide.' },
  { de: 27.6, ate: 31.7, y: 70, t: 62, f: 'E o dinheiro do mês, até o fim.' },
  { de: 0.2, ate: 1.95, y: 70, t: 62, f: 'O papel sai pronto.', papel: 1 },
  { de: 2.05, ate: 4.4, y: 70, t: 62, f: 'E assinado, com o certificado de quem atendeu.', papel: 1 },
  { de: 32.2, ate: 34.3, y: 70, t: 62, f: 'Errou?' },
  { de: 34.6, ate: 38.3, y: 70, t: 62, f: 'Desfaz.' },
  { de: 38.9, ate: 41.7, y: 70, t: 62, f: 'Com a cara da sua clínica.' },
  { de: 43.6, ate: 99, y: 640, t: 92, f: 'silvea' },
  { de: 44.4, ate: 99, y: 765, t: 38, f: 'Tudo da clínica. E tudo tem volta.', leve: 1 },
];

// Folhas em leque, a do meio por último: é ela que chega perto da câmera.
const FOLHAS = ['laudo', 'atestado', 'pedido', 'comprovante', 'receita'].map((n, i) => {
  const e = new Image(); e.src = `telas/papel-${n}.png`; e.className = 'folha'; $('papeis').append(e);
  return { e, lado: [-2, -1, 1, 2, 0][i], i };
});
const IMG = {};
const camera = $('camera');
const usa = [...new Set([...TELAS.map((x) => x.img), 'desfeito', 'aroeira'])];
for (const n of usa) { const i = new Image(); i.src = `telas/${n}.png`; IMG[n] = i; camera.append(i); }
const CORPO = Array.from({ length: 24 }, (_, i) => { const e = new Image(); e.src = `telas/corpo${i}.png`; const [x, y, w, h] = L.quadroCorpo; e.style.cssText = `left:${x}px;top:${y}px;width:${w}px;height:${h}px`; return e; });
const giro = document.createElement('div');
giro.style.cssText = 'position:absolute;left:0;top:0;width:1440px;height:960px;transform-origin:0 0';
giro.append(...CORPO); camera.append(giro);
for (const x of FRASES) {
  x.e = document.createElement('p'); x.e.className = 'frase';
  x.e.style.cssText = `position:absolute;top:${x.y}px;font-size:${x.t}px;${x.leve ? 'font-weight:500;color:#57534B;letter-spacing:-.01em' : ''}`;
  x.e.append(...x.f.split(/(?<= )/).map((p) => { const s = document.createElement('span'); s.textContent = p; return s; }));
  $('frases').append(x.e);
}

function olha(t) {
  let i = 0;
  while (i + 1 < TELAS.length && TELAS[i + 1].de <= t) i++;
  let k = i;
  while (!TELAS[k].cam) k--;
  const c = TELAS[k].cam;
  let j = 0;
  while (j + 1 < c.length && c[j + 1][0] <= t) j++;
  const [a, b] = [c[j], c[Math.min(j + 1, c.length - 1)]];
  const p = a === b ? 1 : macia(trecho(t, a[0], b[0]));
  return { i, x: entre(a[1], b[1], p), y: entre(a[2], b[2], p), z: entre(a[3], b[3], p) };
}

/* Tempo da história. Aos 34,6 ela volta do caixa até a chegada, cada vez mais devagar. */
const conta = (t) => (t < 34.5 ? Math.min(t, 31.8) : entre(31.8, 11.6, curva(trecho(t, 34.5, 37.6))));

function papeis(p) {
  $('papeis').style.display = p > 0 && p < PAPEL.dura ? 'block' : 'none';
  $('papeis').style.background = `rgba(255,255,255,${macia(trecho(p, 0, 0.45)) - macia(trecho(p, PAPEL.dura - 0.4, PAPEL.dura))})`;
  const perto = macia(trecho(p, 1.75, 2.75)), desce = trecho(p, PAPEL.dura - 0.55, PAPEL.dura - 0.05) ** 2;
  for (const { e, lado, i } of FOLHAS) {
    const sobe = curva(trecho(p, 0.1 + i * 0.1, 1.1 + i * 0.1));
    const longe = lado ? Math.sign(lado) * 620 * perto : 0;
    // A folha do meio cresce em volta da assinatura.
    const z = lado ? 1 : entre(1.04, 2.1, perto), y = lado ? 26 * Math.abs(lado) : entre(0, -150, perto), x = lado ? 0 : entre(0, 240, perto);
    e.style.transform = `translate(${lado * 318 + longe + x}px,${y + (1 - sobe) * 1050 + desce * 1300}px) rotate(${lado * 3.2 * sobe}deg) scale(${z})`;
  }
}

function quadro(real) {
  const p = real - PAPEL.em;
  const t = p <= 0 ? real : Math.max(PAPEL.em, real - PAPEL.dura);
  papeis(p);
  const h = conta(t);
  // A gota cai, amassa, e a tela nasce dela. No fim a tela volta para a gota.
  const cai = trecho(t, 3.0, 3.75);
  const abre = curva(trecho(t, 4.05, 5.0)) - curva(trecho(t, 42.0, 42.9));
  const J = { w: entre(150, 1640, abre), h: entre(150, 820, abre) };
  const jx = 960, jy = entre(500, 620, abre);
  const janela = $('janela');
  const visivel = abre > 0.001;
  janela.style.cssText = `display:${visivel ? 'block' : 'none'};left:${jx - J.w / 2}px;top:${jy - J.h / 2}px;width:${J.w}px;height:${J.h}px;border-radius:${entre(75, 30, abre)}px;box-shadow:0 0 0 1px #1B17120F, 0 ${40 * abre}px ${110 * abre}px -30px #1B171240`;
  $('ouro').style.opacity = 1 - trecho(abre, 0.25, 0.8);

  // Câmera
  const c = olha(h);
  if (t > 38.5) { c.x = 720; c.y = 360; c.z = 1; }
  const base = J.w / 1440 * c.z;
  const [ox, oy] = [Math.min(0, Math.max(J.w - 1440 * base, J.w / 2 - c.x * base)), Math.min(0, Math.max(J.h - 960 * base, J.h / 2 - c.y * base))];
  const lente = `translate(${ox}px,${oy}px) scale(${base})`;
  for (const n of usa) IMG[n].style.opacity = 0;
  const mostra = (n, o) => { IMG[n].style.opacity = o; IMG[n].style.transform = lente; camera.append(IMG[n]); };
  giro.style.opacity = 0;
  if (t >= 38.4) {
    // Outra clínica: a cor entra de um lado ao outro.
    mostra('agenda', 1); mostra('aroeira', 1);
    IMG.aroeira.style.clipPath = `inset(0 ${100 - 100 * curva(trecho(t, 39.4, 40.9))}% 0 0)`;
  } else {
    const atual = TELAS[c.i], antes = TELAS[c.i - 1];
    if (antes) mostra(antes.img, 1);
    mostra(atual.img, antes ? macia(trecho(h, atual.de, atual.de + 0.28)) : 1);
    if (atual.img === 'folha4' && h > 18.6) {
      giro.style.opacity = 1; giro.style.transform = lente; camera.append(giro);
      const g = Math.round(23 * macia(trecho(h, 18.9, 21.3)));
      CORPO.forEach((e, i) => (e.style.opacity = i === g ? 1 : 0));
    }
    // Voltou: quem tinha chegado está de novo só confirmado.
    if (t > 37.3) mostra('desfeito', macia(trecho(t, 37.3, 37.7)));
  }

  // Mão
  const q = t < 34.5 ? TOQUES.find((x) => h >= x.de && h <= x.ate) : null;
  $('mao').style.opacity = q ? Math.min(trecho(h, q.de, q.de + 0.2), 1 - trecho(h, q.ate - 0.12, q.ate)) : 0;
  $('toque').style.opacity = 0;
  if (q) {
    const p = curva(trecho(h, q.de, q.em - 0.15));
    const [x, y] = [jx - J.w / 2 + ox + q.x * base, jy - J.h / 2 + oy + q.y * base];
    const aperta = 1 - 0.16 * Math.sin(Math.PI * trecho(h, q.em - 0.12, q.em + 0.12));
    $('mao').style.transform = `translate(${entre(x + 340, x, p)}px,${entre(y + 260, y, p)}px) scale(${aperta * 1.5})`;
    const o = trecho(h, q.em - 0.02, q.ate);
    $('toque').style.opacity = o > 0 ? 1 - o : 0;
    $('toque').style.transform = `translate(${x}px,${y}px) scale(${entre(0.2, 1.3, curva(o))})`;
  }

  // Gota: a queda, a volta do tempo e a assinatura
  const g = $('gota');
  let G = null;
  if (t >= 3.0 && t < 4.35) {
    const amassa = Math.sin(Math.PI * trecho(t, 3.72, 4.05));
    G = [960, entre(-160, 500, cai * cai), 1 + amassa * 0.28, 1 - amassa * 0.3, 0, 1 - trecho(t, 4.05, 4.3), 1];
  } else if (t >= 34.3 && t < 38.3) {
    // Enquanto volta, a gota gira ao contrário no canto.
    const some = 1 - trecho(t, 37.9, 38.2), nasce = curva(trecho(t, 34.3, 34.8));
    G = [1770, 105, 0.5 * nasce, 0.5 * nasce, -1080 * curva(trecho(t, 34.5, 37.6)), some, 1];
  } else if (t >= 42.45) {
    const n = curva(trecho(t, 42.5, 43.5));
    G = [960, entre(500, 430, n), entre(0.75, 1.35, n), entre(0.75, 1.35, n), 0, trecho(t, 42.45, 42.7), curva(trecho(t, 42.9, 44))];
  }
  g.style.opacity = G ? G[5] : 0;
  if (G) { g.style.transform = `translate(${G[0] - 100}px,${G[1] - 100}px) rotate(${G[4]}deg) scale(${G[2]},${G[3]})`; $('canal').style.strokeDashoffset = 1 - G[6]; }

  // Frases, palavra por palavra
  for (const x of FRASES) {
    const t = x.papel ? p : p <= 0 ? real : Math.max(PAPEL.em, real - PAPEL.dura);
    const n = x.e.children.length;
    [...x.e.children].forEach((s, i) => {
      const p = curva(trecho(t, x.de + i * 0.07, x.de + i * 0.07 + 0.7)), sai = trecho(t, x.ate - 0.3, x.ate);
      s.style.opacity = Math.min(1, p * 1.4) * (1 - sai);
      s.style.transform = `translateY(${(1 - p) * 34 - sai * 16}px)`;
    });
    x.e.style.visibility = n && t >= x.de && t <= x.ate ? 'visible' : 'hidden';
  }
  $('credito').style.opacity = Math.max(trecho(t, 18.2, 18.6) - trecho(t, 21.3, 21.6), trecho(t, 44.8, 45.3));
}

window.quadro = quadro;
window.DURA = DURA;
window.pronto = Promise.all([document.fonts.load('600 60px Onest'), document.fonts.load('500 40px Onest'), ...[...Object.values(IMG), ...CORPO, ...FOLHAS.map((f) => f.e)].map((i) => i.decode())]).then(() => quadro(0));
if (!location.hash) {
  const ajusta = () => ($('palco').style.transform = `scale(${Math.min(innerWidth / 1920, innerHeight / 1080)})`);
  ajusta(); addEventListener('resize', ajusta);
  window.pronto.then(() => { const z = performance.now(); const passo = (n) => { quadro(((n - z) / 1000) % DURA); requestAnimationFrame(passo); }; requestAnimationFrame(passo); });
}
