/** O cão e o gato: junta as duas metades, engorda, emagrece e muda de porte. Sem tela: testa em Node. */
import type { Ponto } from '../../../corpo/dados';
import { abreModelo, type Malha } from '../../../corpo/malha';
import caoOrgaos from './modelo/cao-orgaos.bin?url';
import caoOssos from './modelo/cao-ossos.bin?url';
import caoPele from './modelo/cao-pele.bin?url';
import gatoOrgaos from './modelo/gato-orgaos.bin?url';
import gatoOssos from './modelo/gato-ossos.bin?url';
import gatoPele from './modelo/gato-pele.bin?url';

export type Esp3d = 'cao' | 'gato';
export type Parte = 'pele' | 'orgaos' | 'ossos';
/** Uma peça que muda de forma: `base` é a nota 5 no porte médio, e é nela que as marcas são guardadas. */
export interface Peca extends Malha {
  base: Float32Array;
  /** Quanto cada ponto anda da nota 5 até as notas 1, 3, 7 e 9. */
  notas?: Float32Array[];
}
const ONDE: Record<Esp3d, Record<Parte, string>> = {
  cao: { pele: caoPele, orgaos: caoOrgaos, ossos: caoOssos },
  gato: { pele: gatoPele, orgaos: gatoOrgaos, ossos: gatoOssos },
};
/** O que é igual dos dois lados vem pela metade no arquivo. */
const METADE = ['pele', 'nariz', 'olhos', 'ossos'];

export function monta(buf: ArrayBuffer): Map<string, Peca> {
  const cru = abreModelo(buf);
  const r = new Map<string, Peca>();
  let fim = 4 + new DataView(buf).getUint32(0, true);
  for (const m of cru.values()) fim += (m.V.length / 7) * 7 + (m.I.length / 3) * 9;
  for (const [k, m] of cru) r.set(k, METADE.includes(k) ? espelha(m, k === 'pele' && fim < buf.byteLength ? leNotas(buf, fim, m.V.length / 7) : undefined) : { ...m, base: posicoes(m.V) });
  return r;
}
function posicoes(V: Float32Array): Float32Array {
  const b = new Float32Array((V.length / 7) * 3);
  for (let i = 0, j = 0; i < V.length; i += 7, j += 3) for (let k = 0; k < 3; k++) b[j + k] = V[i + k]!;
  return b;
}
function leNotas(buf: ArrayBuffer, de: number, nv: number): Float32Array[] {
  const b = new Uint8Array(buf, de);
  return [0, 1, 2, 3].map((n) => {
    const d = new Float32Array(nv * 3);
    for (let k = 0; k < 3; k++) {
      let q = 0;
      const p = (n * 3 + k) * nv * 2;
      for (let i = 0; i < nv; i++) {
        const z = b[p + i]! | (b[p + nv + i]! << 8);
        q += (z >> 1) ^ -(z & 1);
        d[i * 3 + k] = q * 0.0005;
      }
    }
    return d;
  });
}
/** A metade direita é a esquerda no espelho. Os pontos do meio são de uma só: por ali não passa risco. */
function espelha(m: Malha, notas?: Float32Array[]): Peca {
  const nv = m.V.length / 7;
  const par = new Uint32Array(nv);
  const de: number[] = [];
  for (let i = 0; i < nv; i++) par[i] = m.V[i * 7]! < 1e-5 ? i : nv + de.push(i) - 1;
  const n = nv + de.length;
  const V = new Float32Array(n * 7);
  V.set(m.V);
  de.forEach((i, j) => {
    for (let k = 0; k < 7; k++) V[(nv + j) * 7 + k] = m.V[i * 7 + k]! * (k ? 1 : -1);
  });
  const I = new Uint32Array(m.I.length * 2);
  I.set(m.I);
  for (let i = 0; i < m.I.length; i += 3) {
    I[m.I.length + i] = par[m.I[i]!]!;
    I[m.I.length + i + 1] = par[m.I[i + 2]!]!;
    I[m.I.length + i + 2] = par[m.I[i + 1]!]!;
  }
  const r: Peca = { V, I, min: m.min, max: m.max, centro: m.centro, base: posicoes(V) };
  if (notas) {
    r.notas = notas.map((d) => {
      const t = new Float32Array(n * 3);
      t.set(d);
      de.forEach((i, j) => {
        for (let k = 0; k < 3; k++) t[(nv + j) * 3 + k] = d[i * 3 + k]! * (k ? 1 : -1);
      });
      return t;
    });
  }
  ajeita(r);
  return r;
}

/** Quanto entra de cada nota escrita: entre duas, um pouco de cada. */
export function mistura(nota: number): [number, number, number, number] {
  const w: [number, number, number, number] = [0, 0, 0, 0];
  const n = Math.max(1, Math.min(9, nota));
  if (n < 3) {
    w[0] = (3 - n) / 2;
    w[1] = (n - 1) / 2;
  } else if (n < 5) w[1] = (5 - n) / 2;
  else if (n <= 7) w[2] = (n - 5) / 2;
  else {
    w[2] = (9 - n) / 2;
    w[3] = (n - 7) / 2;
  }
  return w;
}
const passa = (a: number, b: number, v: number): number => {
  const t = Math.max(0, Math.min(1, (v - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
/** Porte de -1, pequeno, a 1, grande. No pequeno a cabeça pesa mais e a perna é curta. O passo solta uma perna da outra. */
export function ajustaPorte(p: Ponto, t: number, esp: Esp3d, passo = 1): Ponto {
  let [x, y, z] = p;
  const alto = esp === 'cao' ? 0.36 : 0.25;
  if (passo && y < alto) z += Math.sign(x) * passa(0, 0.03, Math.abs(x)) * (z > 0 ? 0.026 : -0.03) * (1 - y / alto) ** 1.2;
  if (!t || esp !== 'cao') return [x, y, z];
  const a = Math.abs(t);
  const cab = t < 0 ? 1 + 0.24 * a : 1 - 0.09 * a;
  const w = passa(0.27, 0.42, z) * passa(0.5, 0.64, y);
  const k = 1 + (cab - 1) * w;
  const f = Math.max(0, z - 0.47) * (t < 0 ? -0.2 * a : 0.07 * a);
  [x, y, z] = [x * k, 0.7 + (y - 0.7) * k, 0.34 + (z + f - 0.34) * k];
  const perna = t < 0 ? 1 - 0.3 * a : 1 + 0.07 * a;
  y = y < 0.34 ? y * perna : y - 0.34 * (1 - perna);
  const e = t < 0 ? 1 - 0.13 * a : 1 + 0.09 * a;
  return [x * e * (t > 0 ? 1.03 : 1), y * e, z * e * (t < 0 ? 0.95 : 1)];
}
/** No animal magro a barriga sobe, e o que está dentro dela sobe junto. */
export function recolhe(p: Ponto, nota: number, esp: Esp3d): Ponto {
  if (nota >= 5) return p;
  const topo = esp === 'cao' ? 0.6 : 0.47;
  const k = ((5 - nota) / 4) * passa(0.02, -0.14, p[2]) * (p[1] < topo ? 1 : 0);
  return [p[0] * (1 - 0.3 * k), topo + (p[1] - topo) * (1 - 0.42 * k), p[2]];
}
export function deforma(m: Peca, nota: number, porte: number, esp: Esp3d, dentro = false): void {
  const { V, base, notas } = m;
  const w = mistura(nota);
  for (let i = 0, j = 0; j < base.length; i += 7, j += 3) {
    let p: Ponto = [base[j]!, base[j + 1]!, base[j + 2]!];
    if (notas) {
      for (let n = 0; n < 4; n++) {
        const q = w[n]!;
        if (q) for (let k = 0; k < 3; k++) p[k] = p[k]! + notas[n]![j + k]! * q;
      }
    } else if (dentro) p = recolhe(p, nota, esp);
    p = ajustaPorte(p, porte, esp);
    V[i] = p[0];
    V[i + 1] = p[1];
    V[i + 2] = p[2];
  }
  ajeita(m);
}
/** Normais e caixa de novo, depois que os pontos andaram. */
function ajeita(m: Peca): void {
  const { V, I } = m;
  const min: Ponto = [9, 9, 9];
  const max: Ponto = [-9, -9, -9];
  for (let i = 0; i < V.length; i += 7) {
    V[i + 3] = V[i + 4] = V[i + 5] = 0;
    for (let k = 0; k < 3; k++) {
      const v = V[i + k]!;
      if (v < min[k]!) min[k] = v;
      if (v > max[k]!) max[k] = v;
    }
  }
  for (let i = 0; i < I.length; i += 3) {
    const a = I[i]! * 7;
    const c = I[i + 1]! * 7;
    const d = I[i + 2]! * 7;
    const x1 = V[c]! - V[a]!;
    const y1 = V[c + 1]! - V[a + 1]!;
    const z1 = V[c + 2]! - V[a + 2]!;
    const x2 = V[d]! - V[a]!;
    const y2 = V[d + 1]! - V[a + 1]!;
    const z2 = V[d + 2]! - V[a + 2]!;
    const x = y1 * z2 - z1 * y2;
    const y = z1 * x2 - x1 * z2;
    const z = x1 * y2 - y1 * x2;
    for (let k = 0; k < 3; k++) {
      const q = I[i + k]! * 7;
      V[q + 3] = V[q + 3]! + x;
      V[q + 4] = V[q + 4]! + y;
      V[q + 5] = V[q + 5]! + z;
    }
  }
  for (let i = 3; i < V.length; i += 7) {
    const l = Math.hypot(V[i]!, V[i + 1]!, V[i + 2]!) || 1;
    V[i] = V[i]! / l;
    V[i + 1] = V[i + 1]! / l;
    V[i + 2] = V[i + 2]! / l;
  }
  m.min = min;
  m.max = max;
  m.centro = [(min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2];
}

/** O ponto da peça mais perto deste. `agora` procura no corpo como está, sem isso procura na base. */
export function perto(m: Peca, p: Ponto, agora = false): number {
  const t = agora ? m.V : m.base;
  const s = agora ? 7 : 3;
  let r = 0;
  let d = 99;
  for (let i = 0; i < t.length; i += s) {
    const e = (t[i]! - p[0]) ** 2 + (t[i + 1]! - p[1]) ** 2 + (t[i + 2]! - p[2]) ** 2;
    if (e < d) {
      d = e;
      r = i / s;
    }
  }
  return r;
}
export const naBase = (m: Peca, i: number): Ponto => [m.base[i * 3]!, m.base[i * 3 + 1]!, m.base[i * 3 + 2]!];
export const agora = (m: Peca, i: number): Ponto => [m.V[i * 7]!, m.V[i * 7 + 1]!, m.V[i * 7 + 2]!];
export const paraFora = (m: Peca, i: number): Ponto => [m.V[i * 7 + 3]!, m.V[i * 7 + 4]!, m.V[i * 7 + 5]!];

const vindo = new Map<string, Promise<Map<string, Peca>>>();
/** Cada parte vem uma vez, e só quando alguém abre. Quem recebe pode deformar: a peça é uma por tela. */
export async function busca(esp: Esp3d, p: Parte): Promise<Map<string, Peca>> {
  const url = ONDE[esp][p];
  let v = vindo.get(url);
  if (!v) {
    v = fetch(url).then(async (r) => {
      if (!r.ok) throw new Error('modelo');
      return monta(await r.arrayBuffer());
    });
    v.catch(() => vindo.delete(url));
    vindo.set(url, v);
  }
  return v;
}
