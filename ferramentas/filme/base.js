/* O que serve aos dois cortes do filme: a curva da casa, o tempo e as fotos das telas. */
const $ = (id) => document.getElementById(id);
const L = window.LUGAR, R = window.ROLO;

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

const IMG = {};
const pega = (n) => (IMG[n] ??= (() => { const i = new Image(); i.src = `telas/${n}${/\.jpg$/.test(n) ? '' : '.png'}`; return i; })());
const rolo = (n) => R[n].map((_, i) => `${n}-${i}.jpg`);
