/** A gota da marca em volume, a única peça do site feita ao vivo. As outras chegam filmadas, em `quadros.ts`. Sem tela: testa em Node. */
import type { Malha } from '../corpo/malha';
import type { Ponto } from '../corpo/dados';

export type Forma = Pick<Malha, 'V' | 'I'>;
const TAU = Math.PI * 2;

/** Refaz as normais a partir das faces, com o peso da área de cada uma. */
function normais({ V, I }: Forma): void {
  for (let i = 0; i < V.length; i += 7) V[i + 3] = V[i + 4] = V[i + 5] = 0;
  for (let i = 0; i < I.length; i += 3) {
    const [a, b, c] = [I[i]! * 7, I[i + 1]! * 7, I[i + 2]! * 7];
    const [x1, y1, z1] = [V[b]! - V[a]!, V[b + 1]! - V[a + 1]!, V[b + 2]! - V[a + 2]!];
    const [x2, y2, z2] = [V[c]! - V[a]!, V[c + 1]! - V[a + 1]!, V[c + 2]! - V[a + 2]!];
    const [x, y, z] = [y1 * z2 - z1 * y2, z1 * x2 - x1 * z2, x1 * y2 - y1 * x2];
    for (const k of [a, b, c]) {
      V[k + 3]! += x;
      V[k + 4]! += y;
      V[k + 5]! += z;
    }
  }
  for (let i = 3; i < V.length; i += 7) {
    const l = Math.hypot(V[i]!, V[i + 1]!, V[i + 2]!) || 1;
    for (let k = 0; k < 3; k++) V[i + k]! /= l;
  }
}

/** Uma grade de `a` por `b` pontos que uma conta põe no lugar. */
function grade(a: number, b: number, p: (u: number, v: number) => Ponto, luz = 1): Forma {
  const V = new Float32Array((a + 1) * (b + 1) * 7);
  const I = new Uint32Array(a * b * 6);
  for (let i = 0, k = 0; i <= a; i++) for (let j = 0; j <= b; j++, k += 7) V.set([...p(i / a, j / b), 0, 0, 0, luz], k);
  for (let i = 0, k = 0; i < a; i++) {
    for (let j = 0; j < b; j++, k += 6) {
      const q = i * (b + 1) + j;
      I.set([q, q + b + 1, q + 1, q + 1, q + b + 1, q + b + 2], k);
    }
  }
  const m = { V, I };
  normais(m);
  return m;
}
/** Junta as normais da emenda de uma volta inteira. */
function fecha(m: Forma, a: number, b: number): Forma {
  for (let i = 0; i <= a; i++) {
    const p = i * (b + 1) * 7;
    const q = p + b * 7;
    const s = [3, 4, 5].map((k) => m.V[p + k]! + m.V[q + k]!);
    const l = Math.hypot(...s) || 1;
    s.forEach((x, k) => (m.V[p + 3 + k] = m.V[q + 3 + k] = x / l));
  }
  return m;
}

/** Quanto a gota mede em cada direção. Igual à conta do sombreador. */
export const raioDaGota = (y: number): number => 0.77 + 0.48 * Math.min(1, Math.max(0, (y - 0.5) / 0.5)) ** 5;
/** O corte em S da marca, no desenho dela: curvas de `Gota.svelte`, com o meio da gota em 0. */
const S: number[][] = [[24, 0, 24, 11, 14.5, 14, 16, 22.5], [16, 22.5, 17.5, 31, 31, 29, 31.5, 37], [31.5, 37, 31.8, 41.5, 28, 45, 25, 48]];
export const RISCO: [number, number][] = S.flatMap((c) =>
  Array.from({ length: 14 }, (_, i): [number, number] => {
    const t = i / 13;
    const u = 1 - t;
    const f = (k: number): number => u * u * u * c[k]! + 3 * u * u * t * c[k + 2]! + 3 * u * t * t * c[k + 4]! + t * t * t * c[k + 6]!;
    return [(f(0) - 24) / 22, (29.5 - f(1)) / 22];
  }),
);
/** A gota da marca em volume, com o S cavado de lado a lado. */
export function gota(fina = 230): Forma {
  const escuro: number[] = [];
  const m = grade(fina, fina, (u, v) => {
    // Mais pontos perto da ponta, onde a curva fecha.
    const t = Math.PI * u;
    const [sy, cy] = [Math.sin(t), Math.cos(t)];
    const a = v * TAU;
    const r = raioDaGota(cy);
    let [x, y, z] = [-Math.cos(a) * sy * r, cy * r, Math.sin(a) * sy * r];
    let d = 9;
    let abre = 0;
    for (let i = 0; i < RISCO.length - 1; i++) {
      const [ax, ay] = RISCO[i]!;
      const [bx, by] = [RISCO[i + 1]![0] - ax, RISCO[i + 1]![1] - ay];
      const k = Math.min(1, Math.max(0, ((x - ax) * bx + (y - ay) * by) / (bx * bx + by * by || 1)));
      const e = Math.hypot(x - ax - bx * k, y - ay - by * k);
      // O corte nasce fino na ponta e só depois ganha corpo: a ponta continua ponta.
      if (e < d) [d, abre] = [e, Math.min(1, Math.max(0, (i + k) / 9 - 0.15))];
    }
    const f = Math.min(1, Math.max(0, 1 - d / 0.105));
    const cava = 1 - 0.17 * f * f * (3 - 2 * f) * abre;
    escuro.push(1 - Math.min(1, Math.max(0, (0.092 - d) / 0.026)) * Math.min(1, abre * 3));
    return [x, y, z * cava];
  });
  // O fundo do corte fica no escuro: é ele que desenha a marca.
  escuro.forEach((o, i) => (m.V[i * 7 + 6] = o));
  return fecha(m, fina, fina);
}
