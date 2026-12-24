/** As peças do site: as que vêm recortadas em arquivo e as que nascem de conta. Sem tela: testa em Node. */
import { abreModelo, type Malha } from '../corpo/malha';
import type { Ponto } from '../corpo/dados';

export type Forma = Pick<Malha, 'V' | 'I'>;
const TAU = Math.PI * 2;

const ARQUIVOS = import.meta.glob<string>('./pecas/*.bin', { query: '?url', import: 'default', eager: true });
export async function busca(nome: string): Promise<Map<string, Malha>> {
  const r = await fetch(ARQUIVOS[`./pecas/${nome}.bin`]!);
  if (!r.ok) throw new Error('peca');
  return abreModelo(await r.arrayBuffer());
}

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

/** Divide cada face em quatro e arredonda (Loop): o arquivo viaja leve e a peça aguenta a câmera de perto. */
export function alisa(m: Forma): Forma {
  const { V, I } = m;
  const n = V.length / 7;
  const arestas = new Map<number, [novo: number, a: number, b: number, c: number, d: number]>();
  const viz: number[][] = Array.from({ length: n }, () => []);
  let total = n;
  const meio = (a: number, b: number, c: number): number => {
    const k = a < b ? a * n + b : b * n + a;
    const e = arestas.get(k);
    if (e) {
      e[4] = c;
      return e[0];
    }
    arestas.set(k, [total, a, b, c, -1]);
    viz[a]!.push(b);
    viz[b]!.push(a);
    return total++;
  };
  const J = new Uint32Array(I.length * 4);
  for (let i = 0, j = 0; i < I.length; i += 3) {
    const [a, b, c] = [I[i]!, I[i + 1]!, I[i + 2]!];
    const [x, y, z] = [meio(a, b, c), meio(b, c, a), meio(c, a, b)];
    for (const v of [a, x, z, x, b, y, z, y, c, x, y, z]) J[j++] = v;
  }
  const W = new Float32Array(total * 7);
  const beira = new Map<number, number[]>();
  for (const [novo, a, b, c, d] of arestas.values()) {
    if (d < 0) {
      (beira.get(a) ?? beira.set(a, []).get(a)!).push(b);
      (beira.get(b) ?? beira.set(b, []).get(b)!).push(a);
    }
    for (const k of [0, 1, 2]) W[novo * 7 + k] = d < 0 ? (V[a * 7 + k]! + V[b * 7 + k]!) / 2 : (V[a * 7 + k]! + V[b * 7 + k]!) * 0.375 + (V[c * 7 + k]! + V[d * 7 + k]!) * 0.125;
    W[novo * 7 + 6] = (V[a * 7 + 6]! + V[b * 7 + 6]!) / 2;
  }
  for (let i = 0; i < n; i++) {
    const na = beira.get(i);
    const vs = na ?? viz[i]!;
    const q = vs.length;
    const w = na ? (q === 2 ? 0.125 : 0) : q === 3 ? 0.1875 : q ? 0.375 / q : 0;
    for (const k of [0, 1, 2]) {
      let s = 0;
      for (const j of vs) s += V[j * 7 + k]!;
      W[i * 7 + k] = V[i * 7 + k]! * (1 - w * q) + s * w;
    }
    W[i * 7 + 6] = V[i * 7 + 6]!;
  }
  const r = { V: W, I: J };
  normais(r);
  return r;
}

/** O outro lado, no espelho. `soma` devolve os dois lados numa peça só. */
export function espelha(m: Forma, junto: boolean): Forma {
  const V = new Float32Array(m.V);
  const I = new Uint32Array(m.I);
  for (let i = 0; i < V.length; i += 7) {
    V[i] = -V[i]!;
    V[i + 3] = -V[i + 3]!;
  }
  for (let i = 0; i < I.length; i += 3) [I[i], I[i + 1]] = [I[i + 1]!, I[i]!];
  return junto ? une([m, { V, I }]) : { V, I };
}
export function une(ps: Forma[]): Forma {
  const V = new Float32Array(ps.reduce((t, p) => t + p.V.length, 0));
  const I = new Uint32Array(ps.reduce((t, p) => t + p.I.length, 0));
  let v = 0;
  let i = 0;
  for (const p of ps) {
    V.set(p.V, v);
    for (let k = 0; k < p.I.length; k++) I[i + k] = p.I[k]! + v / 7;
    v += p.V.length;
    i += p.I.length;
  }
  return { V, I };
}
/** Metade com o meio em x = 0: os pontos da emenda olham para o próprio plano, e o risco some. */
export function inteiro(m: Forma): Forma {
  const V = new Float32Array(m.V);
  for (let i = 0; i < V.length; i += 7) {
    if (Math.abs(V[i]!) > 0.002) continue;
    const l = Math.hypot(V[i + 4]!, V[i + 5]!) || 1;
    V[i] = V[i + 3] = 0;
    V[i + 4]! /= l;
    V[i + 5]! /= l;
  }
  return espelha({ V, I: m.I }, true);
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
    for (let k = 3; k < 6; k++) m.V[p + k] = m.V[q + k] = (m.V[p + k]! + m.V[q + k]!) / 2;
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

/** Uma rodela da laranja, de `a` até `b` no eixo. As faces vêm com a normal reta: é por ela que o sombreador sabe o que é corte. */
export function rodela(a: number, b: number): Forma {
  const R = (x: number): number => Math.sqrt(Math.max(0, 1 - x * x));
  const N = 72;
  const casca = fecha(grade(Math.max(2, Math.round((b - a) * 22)), N, (u, v) => {
    const x = a + (b - a) * u;
    return [x, Math.cos(v * TAU) * R(x), Math.sin(v * TAU) * R(x)];
  }), Math.max(2, Math.round((b - a) * 22)), N);
  for (let i = 0; i < casca.V.length; i += 7) for (let k = 0; k < 3; k++) casca.V[i + 3 + k] = casca.V[i + k]! * (k ? 1 : 0.7);
  const disco = (x: number, s: number): Forma => {
    const d = grade(8, N, (u, v) => [x, Math.cos(v * TAU * s) * u * R(x), Math.sin(v * TAU * s) * u * R(x)]);
    for (let i = 0; i < d.V.length; i += 7) d.V.set([-s, 0, 0], i + 3);
    return d;
  };
  return une([casca, disco(a, 1), disco(b, -1)]);
}

/** O botão da camisa: disco com beirada e quatro furos. Feito de anéis em volta de cada furo. */
export function botao(): Forma {
  const N = 96;
  const perfil: [number, number][] = [[0.0, 0.10], [0.62, 0.10], [0.70, 0.13], [0.78, 0.20], [0.88, 0.22], [0.97, 0.16], [1, 0], [0.97, -0.13], [0.86, -0.18], [0.6, -0.19], [0, -0.19]];
  const fino = Array.from({ length: 90 }, (_, i): [number, number] => {
    const k = (i / 89) * (perfil.length - 1);
    const j = Math.min(perfil.length - 2, Math.floor(k));
    const t = k - j;
    return [perfil[j]![0] + (perfil[j + 1]![0] - perfil[j]![0]) * t, perfil[j]![1] + (perfil[j + 1]![1] - perfil[j]![1]) * t];
  });
  const furos = [[1, 1], [1, -1], [-1, 1], [-1, -1]].map(([x, y]) => [x! * 0.21, y! * 0.21]);
  return fecha(grade(89, N, (u, v) => {
    const [r, z0] = fino[Math.round(u * 89)]!;
    const [x, y] = [Math.cos(v * TAU) * r, Math.sin(v * TAU) * r];
    let z = z0;
    // O furo afunda dos dois lados até se encontrar: de longe e no escuro, lê-se vazado.
    for (const [fx, fy] of furos) {
      const d = Math.hypot(x - fx!, y - fy!);
      const f = Math.min(1, Math.max(0, (0.135 - d) / 0.05));
      z += (-0.045 - z) * f * f * (3 - 2 * f);
    }
    return [x, y, z];
  }), 89, N);
}
/** A lâmina de água, de onde a voz sai em anéis. */
export function agua(n = 150): Forma {
  return fecha(grade(n, 96, (u, v) => [Math.cos(v * TAU) * u * 1.6, 0, -Math.sin(v * TAU) * u * 1.6]), n, 96);
}

/** O fio da psicologia: `k` em 0 é um nó sem ponta; em 1, uma linha que respira. */
export function pontoDoFio(s: number, k: number, T: number, largo: number): Ponto {
  const a = s * TAU;
  const no: Ponto = [
    0.62 * Math.sin(5 * a + 0.4) + 0.30 * Math.sin(11 * a + 1.2 + T * 0.10),
    0.62 * Math.cos(7 * a + 1.1) + 0.28 * Math.sin(4 * a + 2.0 - T * 0.08),
    0.62 * Math.sin(6 * a + 2.3) + 0.28 * Math.cos(9 * a + 0.3 + T * 0.09),
  ];
  // Solta de fora para dentro: a ponta corre primeiro, o meio do nó é o último a ceder.
  const f0 = Math.min(1, Math.max(0, k * 1.9 - (1 - Math.abs(s * 2 - 1)) * 0.9));
  const f = f0 * f0 * (3 - 2 * f0);
  const linha: Ponto = [(s - 0.5) * largo, 0.10 * Math.sin(s * 15 - T * 0.9) + 0.03 * Math.sin(s * 34 + T * 1.3), 0.12 * Math.cos(s * 12 - T * 0.7)];
  const bojo = Math.sin(f * Math.PI) * 0.35;
  return [0, 1, 2].map((i) => no[i]! + (linha[i]! - no[i]!) * f + (i === 1 ? bojo * Math.sin(a * 2 + 1) : 0)) as Ponto;
}
export const FIO = { voltas: 720, lados: 9 };
/** Refaz o tubo no lugar, a cada quadro em que ele aparece. */
export function fio(m: Forma | null, k: number, T: number, largo: number, grosso = 0.034): Forma {
  const { voltas: n, lados: l } = FIO;
  if (!m) {
    m = { V: new Float32Array((n + 1) * l * 7), I: new Uint32Array(n * l * 6) };
    for (let i = 0, j = 0; i < n; i++) for (let s = 0; s < l; s++, j += 6) {
      const [q, z] = [i * l, (s + 1) % l];
      m.I.set([q + s, q + z, q + l + s, q + z, q + l + z, q + l + s], j);
    }
  }
  let ax: Ponto = [0.2, 0.9, 0.3];
  let p = pontoDoFio(0, k, T, largo);
  let antes = p;
  for (let i = 0; i <= n; i++) {
    const depois = pontoDoFio(Math.min(1, (i + 1) / n), k, T, largo);
    const d: Ponto = [depois[0] - antes[0], depois[1] - antes[1], depois[2] - antes[2]];
    const ld = Math.hypot(...d) || 1;
    const t = d.map((x) => x / ld) as Ponto;
    // Leva o eixo do anel anterior: o tubo não torce.
    const e = ax[0] * t[0] + ax[1] * t[1] + ax[2] * t[2];
    let u: Ponto = [ax[0] - t[0] * e, ax[1] - t[1] * e, ax[2] - t[2] * e];
    const lu = Math.hypot(...u) || 1;
    u = [u[0] / lu, u[1] / lu, u[2] / lu];
    ax = u;
    const w: Ponto = [t[1] * u[2] - t[2] * u[1], t[2] * u[0] - t[0] * u[2], t[0] * u[1] - t[1] * u[0]];
    for (let s = 0; s < l; s++) {
      const [c, g] = [Math.cos((s / l) * TAU), Math.sin((s / l) * TAU)];
      const j = (i * l + s) * 7;
      for (let q = 0; q < 3; q++) {
        const nn = u[q]! * c + w[q]! * g;
        m.V[j + q] = p[q]! + nn * grosso;
        m.V[j + 3 + q] = nn;
      }
      m.V[j + 6] = 1;
    }
    antes = p;
    p = depois;
  }
  return m;
}
