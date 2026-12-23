/** Abre o manequim, espelha a metade que veio no arquivo e refina uma vez. Sem tela: testa em Node. */
export type P3 = [number, number, number];
export type Medida = 'cintura' | 'quadril' | 'braco' | 'panturrilha';
export const MEDIDAS: Medida[] = ['cintura', 'quadril', 'braco', 'panturrilha'];
export type Jeito = 'jovem' | 'magro' | 'gordo' | 'forte' | 'velho' | 'grande';
type Mascara = 'luz' | 'gira' | Medida | 'regata' | 'short';

interface Cabecalho { n: number; t: number; q: number; h: number; cintura: number; quadril: number; panturrilha: number; mascaras: Mascara[]; formas: ['f' | 'm', Jeito, P3[]][] }
export interface Forma { sexo: 0 | 1; jeito: Jeito; P: Float32Array; /** ombro, cotovelo, mão, joelho e tornozelo */ juntas: P3[] }
/** A faixa de pele por onde a fita passa: os pontos finos (`v`), as arestas entre eles e onde a fita está no corpo do meio (`t`, zero fora dela). */
export interface Fita { v: Uint32Array; a: Uint16Array; b: Uint16Array; t: Float32Array }
export interface Malha {
  /** Pontos da malha grossa e da fina. */
  n: number;
  N: number;
  formas: Forma[];
  mascara: Record<Mascara, Float32Array>;
  I: Uint32Array<ArrayBuffer>;
  /** Cada ponto fino é a média com peso de alguns grossos. */
  de: Uint32Array;
  qual: Uint32Array;
  peso: Float32Array;
  /** Triângulos da malha grossa, para a conta do volume. */
  G: Uint32Array;
  fitas: Record<Medida, Fita>;
}

export function abre(buf: ArrayBuffer): Malha {
  const b = new Uint8Array(buf);
  const tam = new DataView(buf).getUint32(0, true);
  const cab = JSON.parse(new TextDecoder().decode(b.subarray(4, 4 + tam))) as Cabecalho;
  const m = cab.n;
  let j = 4 + tam;
  /** Desfaz a diferença com zigue-zague de um plano de 16 bits. */
  const planos = cab.formas.map(() => {
    const v = new Float32Array(m * 3);
    for (let k = 0; k < 3; k++) {
      let s = 0;
      for (let i = 0; i < m; i++) {
        const z = b[j + k * m + i]! | (b[j + 3 * m + k * m + i]! << 8);
        s += (z >> 1) ^ -(z & 1);
        v[i * 3 + k] = s * cab.q;
      }
    }
    j += m * 6;
    return v;
  });
  const meias = cab.mascaras.map(() => {
    const v = new Float32Array(m);
    let s = 0;
    for (let i = 0; i < m; i++) v[i] = (s = (s + b[j + i]!) & 255) / 255;
    j += m;
    return v;
  });
  // O outro lado: ponto do meio é um só, os outros ganham par.
  const par = new Uint32Array(m);
  let n = m;
  for (let i = 0; i < m; i++) par[i] = (b[j + (i >> 3)]! >> (i & 7)) & 1 ? i : n++;
  j += (m + 7) >> 3;
  const T = cab.t;
  const G = new Uint32Array(T * 6);
  const le = (k: number, i: number): number => b[j + k * T + i]! | (b[j + (3 + k) * T + i]! << 8);
  let a = 0;
  for (let i = 0; i < T; i++) {
    const z = le(0, i);
    a += (z >> 1) ^ -(z & 1);
    const c = a + (le(1, i) >> 1);
    const d = a + (le(2, i) >> 1);
    G.set([a, c, d], i * 3);
    G.set([par[a]!, par[d]!, par[c]!], (T + i) * 3);
  }
  const formas = cab.formas.map(([s, jeito, juntas], k): Forma => {
    const P = new Float32Array(n * 3);
    const v = planos[k]!;
    for (let i = 0; i < m; i++) {
      const [x, y, z] = [v[i * 3]!, v[i * 3 + 1]!, v[i * 3 + 2]!];
      P.set([-x, y, z], par[i]! * 3);
      P.set([x, y, z], i * 3);
    }
    return { sexo: s === 'm' ? 1 : 0, jeito, P, juntas };
  });
  const mascara = Object.fromEntries(cab.mascaras.map((nome, k) => {
    const v = new Float32Array(n);
    for (let i = 0; i < m; i++) v[i] = v[par[i]!] = meias[k]![i]!;
    return [nome, v];
  })) as Malha['mascara'];
  const f = refina(G, n);
  const r = { n, formas, mascara, G, ...f } as Malha;
  r.fitas = fitas(r, cab);
  return r;
}

/** Uma volta de subdivisão de Loop (1987): a malha pequena do arquivo vira pele lisa. */
function refina(G: Uint32Array, n: number): Pick<Malha, 'N' | 'I' | 'de' | 'qual' | 'peso'> {
  const meio = new Map<number, { id: number; a: number; b: number; o: number[] }>();
  const viz: Set<number>[] = Array.from({ length: n }, () => new Set());
  let N = n;
  const I = new Uint32Array(G.length * 4);
  const aresta = (a: number, b: number, o: number): number => {
    const k = Math.min(a, b) * n + Math.max(a, b);
    let e = meio.get(k);
    if (!e) meio.set(k, (e = { id: N++, a, b, o: [] }));
    e.o.push(o);
    viz[a]!.add(b);
    viz[b]!.add(a);
    return e.id;
  };
  for (let i = 0; i < G.length; i += 3) {
    const [a, b, c] = [G[i]!, G[i + 1]!, G[i + 2]!];
    const [d, e, f] = [aresta(a, b, c), aresta(b, c, a), aresta(c, a, b)];
    I.set([a, d, f, d, b, e, f, e, c, d, e, f], i * 4);
  }
  const de = new Uint32Array(N + 1);
  const qual: number[] = [];
  const peso: number[] = [];
  for (let i = 0; i < n; i++) {
    const k = viz[i]!.size || 1;
    const w = k === 3 ? 3 / 16 : (0.625 - (0.375 + Math.cos((2 * Math.PI) / k) / 4) ** 2) / k;
    qual.push(i, ...viz[i]!);
    peso.push(1 - w * viz[i]!.size, ...Array<number>(viz[i]!.size).fill(w));
    de[i + 1] = qual.length;
  }
  for (const e of meio.values()) {
    qual.push(e.a, e.b, ...e.o);
    peso.push(...(e.o.length === 2 ? [0.375, 0.375, 0.125, 0.125] : [0.5, 0.5, ...e.o.map(() => 0)]));
    de[e.id + 1] = qual.length;
  }
  return { N, I, de, qual: Uint32Array.from(qual), peso: Float32Array.from(peso) };
}
/** Passa da malha grossa para a fina. */
export function afina(m: Malha, P: Float32Array, r = new Float32Array(m.N * (P.length / m.n))): Float32Array<ArrayBuffer> {
  const c = P.length / m.n;
  const { de, qual, peso, N } = m;
  for (let k = 0; k < c; k++) {
    for (let i = 0, j = 0; i < N; i++) {
      let s = 0;
      for (const f = de[i + 1]!; j < f; j++) s += P[qual[j]! * c + k]! * peso[j]!;
      r[i * c + k] = s;
    }
  }
  return r;
}

/** Onde a fita métrica passa. É achado uma vez, no corpo do meio, e depois anda junto com a pele. */
function fitas(m: Malha, cab: Cabecalho): Malha['fitas'] {
  const j = m.formas.filter((f) => f.jeito === 'jovem');
  const V = afina(m, j[0]!.P.map((v, i) => (v + j[1]!.P[i]!) / 2));
  const gira = afina(m, m.mascara.gira);
  const [o, c, , jo, t] = j[0]!.juntas.map((p, i) => p.map((v, k) => (v + j[1]!.juntas[i]![k]!) / 2) as P3) as [P3, P3, P3, P3, P3];
  // Braço e perna do lado direito da pessoa, que é o x negativo.
  const vira = (p: P3): P3 => [-p[0], p[1], p[2]];
  const corta = (p: P3, d: P3, serve: (i: number) => boolean): Fita => {
    const l = Math.hypot(...d);
    const lado = (i: number): number => ((V[i * 3]! - p[0]) * d[0] + (V[i * 3 + 1]! - p[1]) * d[1] + (V[i * 3 + 2]! - p[2]) * d[2]) / l;
    const v: number[] = [];
    const onde = new Map<number, number>();
    for (let i = 0; i < m.N; i++) if (Math.abs(lado(i)) < 0.09 && serve(i)) onde.set(i, v.push(i) - 1);
    const r: [number, number, number][] = [];
    for (let i = 0; i < m.I.length; i++) {
      const a = m.I[i]!;
      const b = m.I[i % 3 === 2 ? i - 2 : i + 1]!;
      if (a > b || !onde.has(a) || !onde.has(b)) continue;
      const x = lado(a);
      const y = lado(b);
      r.push([onde.get(a)!, onde.get(b)!, x > 0 !== y > 0 ? x / (x - y) : 0]);
    }
    return { v: Uint32Array.from(v), a: Uint16Array.from(r, (x) => x[0]), b: Uint16Array.from(r, (x) => x[1]), t: Float32Array.from(r, (x) => x[2]) };
  };
  const reta = (a: P3, b: P3): P3 => b.map((v, k) => v - a[k]!) as P3;
  const tronco = (i: number): boolean => gira[i]! < 0.5 && Math.abs(V[i * 3]!) < 0.27;
  const [O, C, J, T] = [vira(o), vira(c), vira(jo), vira(t)];
  const em = (cab.panturrilha - J[1]) / (T[1] - J[1]);
  return {
    cintura: corta([0, cab.cintura, 0], [0, 1, 0], tronco),
    quadril: corta([0, cab.quadril, 0], [0, 1, 0], tronco),
    braco: corta(O.map((v, k) => (v + C[k]!) / 2) as P3, reta(O, C), (i) => gira[i]! > 0.6 && V[i * 3]! < 0),
    panturrilha: corta(J.map((v, k) => v + (T[k]! - v) * em) as P3, reta(J, T), (i) => V[i * 3]! < 0 && V[i * 3 + 1]! < cab.quadril),
  };
}
