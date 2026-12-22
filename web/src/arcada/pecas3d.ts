/** As peças da boca: os dentes do modelo, o espelho do outro lado, o canal e o parafuso do implante. */
import type { Ponto } from '../corpo/dados';
import type { Malha } from '../corpo/malha';
import { baixa } from '../corpo/modelo';
import url from './modelo/dentes.bin?url';

export const soma = (a: number[], b: number[], k = 1): Ponto => [a[0]! + b[0]! * k, a[1]! + b[1]! * k, a[2]! + b[2]! * k];
const dentro = (a: number[], b: number[]): number => a[0]! * b[0]! + a[1]! * b[1]! + a[2]! * b[2]!;
export const cruz = (a: number[], b: number[]): Ponto => [a[1]! * b[2]! - a[2]! * b[1]!, a[2]! * b[0]! - a[0]! * b[2]!, a[0]! * b[1]! - a[1]! * b[0]!];
export function norma(a: number[]): Ponto {
  const l = Math.hypot(...a) || 1;
  return [a[0]! / l, a[1]! / l, a[2]! / l];
}

/** Eixos de um dente: `u` do meio para fora do arco, `v` para a bochecha, `h` para a raiz, `o` a ponta. */
export interface Eixos {
  u: Ponto; v: Ponto; h: Ponto; o: Ponto; meio: Ponto;
  mu: number; mv: number; coroa: number; raiz: number;
  /** Do espaço do modelo para o do dente, para o sombreador e para o toque falarem da mesma face. */
  L: Float32Array<ArrayBuffer>;
  canais: number[][][];
}
export interface Peca extends Malha { q?: Eixos }
interface NoArquivo { u: Ponto; v: Ponto; h: Ponto; o: Ponto; m: [number, number, number, number]; r: number[][][] }

let vindo: Promise<Map<string, Malha>> | undefined;
export function dentes(): Promise<Map<string, Malha>> {
  vindo ??= baixa(url);
  // Falhou por rede: a próxima vez tenta de novo.
  vindo.catch(() => (vindo = undefined));
  return vindo;
}

/** A peça de um lado da boca. O modelo só guarda o direito: o esquerdo é ela no espelho. */
export function peca(m: Malha, vira: boolean, gengiva: boolean): Peca {
  const e = vira ? -1 : 1;
  const fx = (p: number[]): Ponto => [p[0]! * e, p[1]!, p[2]!];
  const V = new Float32Array(m.V);
  // As duas metades da gengiva se encostam sem risco no meio.
  if (gengiva) {
    for (let i = 0; i < V.length; i += 7) {
      if (Math.abs(V[i]!) >= 0.0012) continue;
      const l = Math.hypot(V[i + 4]!, V[i + 5]!) || 1;
      V[i] = V[i + 3] = 0;
      V[i + 4] = V[i + 4]! / l;
      V[i + 5] = V[i + 5]! / l;
    }
  }
  const I = vira ? new Uint32Array(m.I) : m.I;
  if (vira) {
    for (let i = 0; i < V.length; i += 7) {
      V[i] = -V[i]!;
      V[i + 3] = -V[i + 3]!;
    }
    for (let i = 0; i < I.length; i += 3) [I[i], I[i + 1]] = [I[i + 1]!, I[i]!];
  }
  const r: Peca = { V, I, centro: fx(m.centro), min: vira ? [-m.max[0], m.min[1], m.min[2]] : m.min, max: vira ? [-m.min[0], m.max[1], m.max[2]] : m.max };
  if (m.x) {
    const x = m.x as NoArquivo;
    const [u, v, h, o] = [fx(x.u), fx(x.v), fx(x.h), fx(x.o)];
    const [mu, mv, c, l] = x.m;
    r.q = {
      u, v, h, o, mu, mv, coroa: c, raiz: l, meio: soma(o, h, c * 0.55),
      canais: x.r.map((f) => f.map((p) => [...fx(p), p[3]!])),
      L: new Float32Array([u[0] / mu, v[0] / mv, h[0] / c, 0, u[1] / mu, v[1] / mv, h[1] / c, 0, u[2] / mu, v[2] / mv, h[2] / c, 0, -dentro(u, o) / mu, -dentro(v, o) / mv, -dentro(h, o) / c, 1]),
    };
  }
  return r;
}

type SoMalha = Pick<Malha, 'V' | 'I'>;
/** Tubo por uma lista de pontos `[x, y, z, raio]`: os canais da raiz. */
export function tubo(fios: number[][][], ponta: number): SoMalha {
  const V: number[] = [];
  const I: number[] = [];
  for (const f of fios) {
    const P: number[][] = [];
    for (let i = 0; i < f.length - 1; i++) for (let j = 0; j < 4; j++) P.push(f[i]!.map((v, k) => v + (f[i + 1]![k]! - v) * (j / 4)));
    P.push(f[f.length - 1]!);
    const b = V.length / 7;
    P.forEach((p, i) => {
      const d = norma(soma(P[Math.min(P.length - 1, i + 1)]!, P[Math.max(0, i - 1)]!, -1));
      const a = norma(cruz(d, [0.3, 0.1, 0.95]));
      const c = cruz(d, a);
      const r = p[3]! * (i === 0 ? 0.35 : i === P.length - 1 ? ponta : 1);
      for (let s = 0; s < 10; s++) {
        const w = (s / 10) * Math.PI * 2;
        const n = soma(a.map((v) => v * Math.cos(w)), c, Math.sin(w));
        V.push(p[0]! + n[0] * r, p[1]! + n[1] * r, p[2]! + n[2] * r, ...n, 1);
        if (i) {
          const q = b + i * 10;
          const z = (s + 1) % 10;
          I.push(q - 10 + s, q - 10 + z, q + s, q - 10 + z, q + z, q + s);
        }
      }
    });
  }
  return { V: new Float32Array(V), I: new Uint32Array(I) };
}
/** Parafuso do implante: torno com rosca, o eixo para baixo, 11 mm. */
export function parafuso(): SoMalha {
  const U = 1 / 40;
  const V: number[] = [];
  const I: number[] = [];
  const A = 28;
  const N = 120;
  const H = 11 * U;
  const pt = (i: number, s: number): Ponto => {
    const y = i / N;
    const w = (s / A) * Math.PI * 2;
    const corpo = y < 0.1 ? 2.15 : 2 - Math.max(0, y - 0.55) * 1.5;
    const rosca = y > 0.13 && y < 0.97 ? 0.42 * Math.abs(((((y * 9 - w / (Math.PI * 2)) % 1) + 1) % 1) * 2 - 1) ** 1.6 : 0;
    const r = (y > 0.985 ? 0.5 : corpo - rosca) * U;
    return [Math.cos(w) * r, -y * H, Math.sin(w) * r];
  };
  for (let i = 0; i <= N; i++) {
    for (let s = 0; s < A; s++) {
      const p = pt(i, s);
      const n = norma(cruz(soma(pt(Math.min(N, i + 1), s), pt(Math.max(0, i - 1), s), -1), soma(pt(i, s + 1), pt(i, s - 1), -1)));
      V.push(...p, ...n, 1);
      if (i) {
        const q = i * A;
        const z = (s + 1) % A;
        I.push(q - A + s, q + s, q - A + z, q - A + z, q + s, q + z);
      }
    }
  }
  const t = V.length / 7;
  V.push(0, 0, 0, 0, 1, 0, 1);
  for (let s = 0; s < A; s++) {
    V.push(...pt(0, s), 0, 1, 0, 1);
    I.push(t, t + 1 + ((s + 1) % A), t + 1 + s);
  }
  return { V: new Float32Array(V), I: new Uint32Array(I) };
}
