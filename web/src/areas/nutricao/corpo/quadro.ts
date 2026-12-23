/** Um corpo pronto para desenhar, e a passagem de um para o outro. */
import { normais, type Corpo, type Estado, type Volta } from './forma';
import { MEDIDAS, type Malha, type Medida, type P3 } from './malha';

/** A fita tem sempre os mesmos pontos: assim ela anda junto com o corpo. */
export const PASSOS = 72;
export interface Quadro { V: Float32Array<ArrayBuffer>; N: Float32Array<ArrayBuffer>; fita: Record<Medida, Fio>; altura: number; largura: number }
export interface Fio { p: Float32Array<ArrayBuffer>; normal: P3; centro: P3; cm: number }

export function fotografa(c: Corpo, e: Estado, bracos: number): Quadro {
  c.molda(e, bracos);
  const V = c.fina();
  const N = new Float32Array(V.length);
  normais(V, c.m.I, N);
  let largura = 0;
  for (let i = 0; i < V.length; i += 3) largura = Math.max(largura, Math.abs(V[i]!));
  return { V, N, fita: Object.fromEntries(MEDIDAS.map((k) => [k, reparte(c.volta(k))])) as Quadro['fita'], altura: e.altura, largura };
}
/** Pontos na mesma direção em qualquer corpo, com uma folga para a fita não afundar na pele. */
function reparte(v: Volta): Fio {
  const { centro: c, normal: n } = v;
  // Dois eixos do plano da fita, começando pela frente.
  const f: P3 = [-n[2] * n[0], -n[2] * n[1], 1 - n[2] * n[2]];
  const l = Math.hypot(...f);
  const e1 = f.map((x) => x / l) as P3;
  const e2: P3 = [n[1] * e1[2] - n[2] * e1[1], n[2] * e1[0] - n[0] * e1[2], n[0] * e1[1] - n[1] * e1[0]];
  const q = v.pontos.map((p) => {
    const d = [p[0] - c[0], p[1] - c[1], p[2] - c[2]] as const;
    return { x: d[0] * e1[0] + d[1] * e1[1] + d[2] * e1[2], y: d[0] * e2[0] + d[1] * e2[1] + d[2] * e2[2] };
  });
  const p = new Float32Array(PASSOS * 3);
  for (let i = 0; i < PASSOS; i++) {
    const a = (i / PASSOS) * Math.PI * 2;
    const [dx, dy] = [Math.cos(a), Math.sin(a)];
    let r = 0;
    for (let j = 0; j < q.length; j++) {
      const [u, w] = [q[j]!, q[(j + 1) % q.length]!];
      const [ex, ey] = [w.x - u.x, w.y - u.y];
      const de = dx * ey - dy * ex;
      if (Math.abs(de) < 1e-12) continue;
      const s = (u.x * dy - u.y * dx) / de;
      const t = (u.x * ey - u.y * ex) / de;
      if (s >= -1e-6 && s <= 1 + 1e-6 && t > r) r = t;
    }
    r += 0.0075;
    for (let k = 0; k < 3; k++) p[i * 3 + k] = c[k]! + (e1[k]! * dx + e2[k]! * dy) * r;
  }
  return { p, normal: n, centro: c, cm: v.cm };
}
const lista = (a: Float32Array, b: Float32Array, t: number): Float32Array<ArrayBuffer> => {
  const r = new Float32Array(a.length);
  for (let i = 0; i < r.length; i++) r[i] = a[i]! + (b[i]! - a[i]!) * t;
  return r;
};
/** O corpo do meio do caminho, para começar dali quando a pessoa muda de ideia no meio. */
export function meioCaminho(a: Quadro, b: Quadro, t: number): Quadro {
  if (t >= 1) return b;
  if (t <= 0) return a;
  const n = (x: number, y: number): number => x + (y - x) * t;
  return {
    V: lista(a.V, b.V, t),
    N: lista(a.N, b.N, t),
    fita: Object.fromEntries(MEDIDAS.map((k) => {
      const [u, v] = [a.fita[k], b.fita[k]];
      return [k, { p: lista(u.p, v.p, t), normal: v.normal, centro: u.centro.map((c, i) => n(c, v.centro[i]!)) as P3, cm: n(u.cm, v.cm) }];
    })) as Quadro['fita'],
    altura: n(a.altura, b.altura),
    largura: n(a.largura, b.largura),
  };
}
/** Os três números de cada ponto que não mudam com a forma: sombra de contato e distância até a barra da regata e do short. */
export function fixos(m: Malha, afina: (P: Float32Array) => Float32Array<ArrayBuffer>): Float32Array<ArrayBuffer> {
  const c = new Float32Array(m.n * 3);
  for (let i = 0; i < m.n; i++) c.set([m.mascara.luz[i]!, m.mascara.regata[i]!, m.mascara.short[i]!], i * 3);
  return afina(c);
}
