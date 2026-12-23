/** Do estado ao corpo: mistura as formas, aperta ou solta cada parte e mede com a fita. */
import { afina, MEDIDAS, type Jeito, type Malha, type Medida, type P3 } from './malha';

export interface Estado {
  /** 0 mulher, 1 homem, no meio quando a ficha não diz. */
  sexo: number;
  /** Do magro (negativo) ao gordo (1) e além, na proporção que o corpo costuma ter. */
  corpo: number;
  forte: number;
  velho: number;
  /** Em metros. */
  altura: number;
  /** Quanto cada parte foge da proporção, para bater com a fita. */
  aperta: Record<Medida, number>;
}
export type Fitas = Record<Medida, number>;
/** A curva da fita no espaço, já fechada, com o centro e o lado para onde ela olha. */
export interface Volta { pontos: P3[]; centro: P3; normal: P3; cm: number }

const tira = (a: P3, b: P3): P3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: P3, b: P3): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cruz = (a: P3, b: P3): P3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const uni = (a: P3): P3 => { const l = Math.hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };

const entre = (V: Float32Array, a: number, b: number, t: number): P3 => [V[a]! + (V[b]! - V[a]!) * t, V[a + 1]! + (V[b + 1]! - V[a + 1]!) * t, V[a + 2]! + (V[b + 2]! - V[a + 2]!) * t];

/** Quanto cada forma do arquivo entra na mistura. */
function pesos(m: Malha, e: Estado): number[] {
  const j: Record<Jeito, number> = { jovem: 1, gordo: Math.max(0, Math.min(1, e.corpo)), grande: Math.max(0, e.corpo - 1), magro: Math.max(0, -e.corpo), forte: e.forte, velho: e.velho };
  return m.formas.map((f) => (f.sexo ? e.sexo : 1 - e.sexo) * j[f.jeito]);
}

export class Corpo {
  readonly m: Malha;
  readonly P: Float32Array;
  #juntas: P3[] = [];
  constructor(m: Malha) {
    this.m = m;
    this.P = new Float32Array(m.n * 3);
  }
  /** Deixa em `P` a malha grossa deste estado, com o pé no chão e a altura pedida. `bracos` é quanto eles descem, em radianos: a conta não precisa, o desenho sim. */
  molda(e: Estado, bracos = 0): void {
    const { m, P } = this;
    const w = pesos(m, e);
    P.fill(0);
    m.formas.forEach((f, k) => {
      const q = w[k]!;
      if (q) for (let i = 0; i < P.length; i++) P[i] = P[i]! + f.P[i]! * q;
    });
    let baixo = 9;
    let alto = -9;
    for (let i = 1; i < P.length; i += 3) {
      if (P[i]! < baixo) baixo = P[i]!;
      if (P[i]! > alto) alto = P[i]!;
    }
    const s = e.altura / (alto - baixo);
    for (let i = 0; i < P.length; i += 3) {
      P[i] = P[i]! * s;
      P[i + 1] = (P[i + 1]! - baixo) * s;
      P[i + 2] = P[i + 2]! * s;
    }
    // As juntas de magro, gordo e forte quase não saem do lugar: valem as do jovem e do velho.
    const soma = [0, 0, 0, 0, 0].map((): P3 => [0, 0, 0]);
    m.formas.forEach((f) => {
      const q = (f.sexo ? e.sexo : 1 - e.sexo) * (f.jeito === 'jovem' ? 1 - e.velho : f.jeito === 'velho' ? e.velho : 0);
      if (q) f.juntas.forEach((p, i) => p.forEach((v, k) => (soma[i]![k] = soma[i]![k]! + v * q)));
    });
    this.#juntas = soma.map((p) => [p[0] * s, (p[1] - baixo) * s, p[2] * s]);
    this.#solta(e.aperta);
    if (bracos) this.#baixaBracos(bracos);
  }
  /** Cresce ou encolhe em volta do eixo de cada parte. Na altura da fita o fator é inteiro e some aos poucos longe dela. */
  #solta(a: Record<Medida, number>): void {
    const { m, P } = this;
    if (!MEDIDAS.some((k) => a[k])) return;
    const tronco = (['cintura', 'quadril'] as const).map((k) => {
      const z = this.#pontos(k).map((p) => p[2]);
      const [t, f] = [Math.min(...z), Math.max(...z)];
      // A barriga cresce para a frente e o quadril para trás, como no corpo.
      return { k, z: k === 'cintura' ? t + (f - t) * 0.32 : t + (f - t) * 0.6 };
    });
    const [o, c, , j, t] = this.#juntas as [P3, P3, P3, P3, P3];
    const membros = [{ k: 'braco', o, d: uni(tira(c, o)) }, { k: 'panturrilha', o: j, d: uni(tira(t, j)) }] as const;
    for (let i = 0; i < m.n; i++) {
      let x = P[i * 3]!;
      const y = P[i * 3 + 1]!;
      let z = P[i * 3 + 2]!;
      let dx = 0;
      let dy = 0;
      let dz = 0;
      for (const q of tronco) {
        const w = m.mascara[q.k][i]! * a[q.k];
        dx += x * w;
        dz += (z - q.z) * w;
      }
      const lado = x < 0 ? -1 : 1;
      for (const q of membros) {
        const w = m.mascara[q.k][i]! * a[q.k];
        if (!w) continue;
        const v: P3 = [x * lado - q.o[0], y - q.o[1], z - q.o[2]];
        const u = dot(v, q.d);
        dx += (v[0] - q.d[0] * u) * w * lado;
        dy += (v[1] - q.d[1] * u) * w;
        dz += (v[2] - q.d[2] * u) * w;
      }
      x += dx;
      z += dz;
      P[i * 3] = x;
      P[i * 3 + 1] = y + dy;
      P[i * 3 + 2] = z;
    }
  }
  /** Até onde os braços deste corpo descem sem entrar na cintura nem no quadril. Pede o corpo já moldado, de braços abertos. */
  descem(alt: number): number {
    const [o, c, h] = this.#juntas as [P3, P3, P3];
    const abre = (p: P3): number => Math.atan2(p[0] - o[0], o[1] - p[1]);
    const largo = (k: Medida): number => Math.max(...this.#pontos(k).map((p) => Math.abs(p[0])));
    const braco = this.mede('braco') / 628;
    const quer = (p: P3, x: number): number => abre(p) - Math.asin(Math.min(1, Math.max(0, (x - o[0]) / Math.hypot(p[0] - o[0], p[1] - o[1]))));
    return Math.max(0, Math.min(0.5, quer(c, largo('cintura') + braco + 0.012 * alt), quer(h, largo('quadril') + 0.035 * alt)));
  }
  #baixaBracos(g: number): void {
    const { m, P } = this;
    const o = this.#juntas[0]!;
    for (let i = 0; i < m.n; i++) {
      const w = m.mascara.gira[i]! * g;
      if (!w) continue;
      const lado = P[i * 3]! < 0 ? -1 : 1;
      const x = P[i * 3]! * lado - o[0];
      const y = P[i * 3 + 1]! - o[1];
      const [co, se] = [Math.cos(w), Math.sin(w)];
      P[i * 3] = (o[0] + x * co + y * se) * lado;
      P[i * 3 + 1] = o[1] - x * se + y * co;
    }
  }
  /** A faixa de pele em volta da fita, já na malha fina. */
  #faixa(k: Medida): Float32Array {
    const { P, m } = this;
    const { v } = m.fitas[k];
    const r = new Float32Array(v.length * 3);
    for (let i = 0; i < v.length; i++) {
      for (let j = m.de[v[i]!]!; j < m.de[v[i]! + 1]!; j++) {
        const q = m.qual[j]! * 3;
        const w = m.peso[j]!;
        r[i * 3] = r[i * 3]! + P[q]! * w;
        r[i * 3 + 1] = r[i * 3 + 1]! + P[q + 1]! * w;
        r[i * 3 + 2] = r[i * 3 + 2]! + P[q + 2]! * w;
      }
    }
    return r;
  }
  /** Por onde a fita passa, seguindo a mesma pele em todo corpo. */
  #pontos(k: Medida, V = this.#faixa(k)): P3[] {
    const f = this.m.fitas[k];
    const r: P3[] = [];
    for (let i = 0; i < f.t.length; i++) if (f.t[i]) r.push(entre(V, f.a[i]! * 3, f.b[i]! * 3, f.t[i]!));
    return r;
  }
  /** A fita fica reta e não entra nas dobras: corta a pele num plano e estica o contorno. */
  volta(k: Medida): Volta {
    const V = this.#faixa(k);
    const p = this.#pontos(k, V);
    const centro = p.reduce((s, q) => [s[0] + q[0] / p.length, s[1] + q[1] / p.length, s[2] + q[2] / p.length] as P3, [0, 0, 0] as P3);
    let n: P3 = [0, 1, 0];
    if (k === 'braco' || k === 'panturrilha') {
      // Soma dos produtos em volta do centro: a normal da curva, mesmo que ela seja um pouco torta.
      const l = [...p].sort((a, b) => Math.atan2(a[2] - centro[2], a[0] - centro[0]) - Math.atan2(b[2] - centro[2], b[0] - centro[0]));
      n = [0, 0, 0];
      l.forEach((a, i) => { const c = cruz(tira(l[(i + 1) % l.length]!, centro), tira(a, centro)); n = [n[0] + c[0], n[1] + c[1], n[2] + c[2]]; });
      n = uni(n);
    }
    const e1 = uni(cruz(n, [0, 0, 1]));
    const e2 = cruz(n, e1);
    const f = this.m.fitas[k];
    const lado = new Float32Array(f.v.length);
    for (let i = 0; i < lado.length; i++) lado[i] = (V[i * 3]! - centro[0]) * n[0] + (V[i * 3 + 1]! - centro[1]) * n[1] + (V[i * 3 + 2]! - centro[2]) * n[2];
    const corte: { x: number; y: number }[] = [];
    for (let i = 0; i < f.a.length; i++) {
      const [u, v] = [lado[f.a[i]!]!, lado[f.b[i]!]!];
      if (u > 0 === v > 0) continue;
      const d = tira(entre(V, f.a[i]! * 3, f.b[i]! * 3, u / (u - v)), centro);
      corte.push({ x: dot(d, e1), y: dot(d, e2) });
    }
    const c = estica(corte);
    let cm = 0;
    c.forEach((a, i) => { const b = c[(i + 1) % c.length]!; cm += Math.hypot(a.x - b.x, a.y - b.y) * 100; });
    return { pontos: c.map((a) => [0, 1, 2].map((i) => centro[i]! + e1[i]! * a.x + e2[i]! * a.y) as P3), centro, normal: n, cm };
  }
  mede(k: Medida): number {
    return this.volta(k).cm;
  }
  /** Em litros. */
  volume(): number {
    const { G } = this.m;
    const { P } = this;
    let v = 0;
    for (let i = 0; i < G.length; i += 3) {
      const [a, b, c] = [G[i]! * 3, G[i + 1]! * 3, G[i + 2]! * 3];
      v += P[a]! * (P[b + 1]! * P[c + 2]! - P[b + 2]! * P[c + 1]!) + P[a + 1]! * (P[b + 2]! * P[c]! - P[b]! * P[c + 2]!) + P[a + 2]! * (P[b]! * P[c + 1]! - P[b + 1]! * P[c]!);
    }
    return (v / 6) * 1000;
  }
  fina(): Float32Array<ArrayBuffer> {
    return afina(this.m, this.P);
  }
}
/** Contorno convexo, na ordem (Andrew, 1979). */
function estica<T extends { x: number; y: number }>(l: T[]): T[] {
  l.sort((a, b) => a.x - b.x || a.y - b.y);
  const meia = (q: T[]): T[] => {
    const r: T[] = [];
    for (const p of q) {
      while (r.length > 1 && (r.at(-1)!.x - r.at(-2)!.x) * (p.y - r.at(-2)!.y) - (r.at(-1)!.y - r.at(-2)!.y) * (p.x - r.at(-2)!.x) <= 0) r.pop();
      r.push(p);
    }
    r.pop();
    return r;
  };
  return [...meia(l), ...meia([...l].reverse())];
}
export function mistura(a: Estado, b: Estado, t: number): Estado {
  const m = (x: number, y: number): number => x + (y - x) * t;
  return { sexo: m(a.sexo, b.sexo), corpo: m(a.corpo, b.corpo), forte: m(a.forte, b.forte), velho: m(a.velho, b.velho), altura: m(a.altura, b.altura), aperta: Object.fromEntries(MEDIDAS.map((k) => [k, m(a.aperta[k], b.aperta[k])])) as Fitas };
}
/** Normais da malha fina, a cada mudança de forma. */
export function normais(V: Float32Array, I: Uint32Array, N: Float32Array): void {
  N.fill(0);
  for (let i = 0; i < I.length; i += 3) {
    const [a, b, c] = [I[i]! * 3, I[i + 1]! * 3, I[i + 2]! * 3];
    const [x1, y1, z1] = [V[b]! - V[a]!, V[b + 1]! - V[a + 1]!, V[b + 2]! - V[a + 2]!];
    const [x2, y2, z2] = [V[c]! - V[a]!, V[c + 1]! - V[a + 1]!, V[c + 2]! - V[a + 2]!];
    const x = y1 * z2 - z1 * y2;
    const y = z1 * x2 - x1 * z2;
    const z = x1 * y2 - y1 * x2;
    for (const k of [a, b, c]) {
      N[k] = N[k]! + x;
      N[k + 1] = N[k + 1]! + y;
      N[k + 2] = N[k + 2]! + z;
    }
  }
  for (let i = 0; i < N.length; i += 3) {
    const l = Math.hypot(N[i]!, N[i + 1]!, N[i + 2]!) || 1;
    N[i] = N[i]! / l;
    N[i + 1] = N[i + 1]! / l;
    N[i + 2] = N[i + 2]! / l;
  }
}
