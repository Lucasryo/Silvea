/** Lê o modelo compactado e responde onde um raio toca nele. Sem tela: testa em Node. */
import type { Ponto } from './dados';

export interface Malha {
  /** x, y, z, normal, luz: sete números por ponto. */
  V: Float32Array<ArrayBuffer>;
  I: Uint32Array<ArrayBuffer>;
  min: Ponto;
  max: Ponto;
  centro: Ponto;
  /** O que o arquivo diz a mais desta peça, como os eixos de um dente. */
  x?: unknown;
}

/** Cada arquivo tem um cabeçalho JSON e, por camada, posições em diferença com zigue-zague e índices pelo mais alto. */
export function abreModelo(buf: ArrayBuffer): Map<string, Malha> {
  const b = new Uint8Array(buf);
  const n = b[0]! | (b[1]! << 8) | (b[2]! << 16);
  const cab = JSON.parse(new TextDecoder().decode(b.subarray(4, 4 + n))) as [string, number, number, Ponto, number, unknown?][];
  const r = new Map<string, Malha>();
  let j = 4 + n;
  for (const [nome, nv, nf, lo, lado, x] of cab) {
    const m = camada(b, j, nv, nf, lo, lado);
    if (x) m.x = x;
    r.set(nome, m);
    j += nv * 7 + nf * 9;
  }
  return r;
}

function camada(b: Uint8Array, de: number, nv: number, nf: number, lo: Ponto, lado: number): Malha {
  const V = new Float32Array(nv * 7);
  const I = new Uint32Array(nf * 3);
  const min: Ponto = [9, 9, 9];
  const max: Ponto = [-9, -9, -9];
  for (let k = 0; k < 3; k++) {
    let q = 0;
    const p = de + k * nv * 2;
    for (let i = 0; i < nv; i++) {
      const z = b[p + i]! | (b[p + nv + i]! << 8);
      q += (z >> 1) ^ -(z & 1);
      const v = lo[k]! + (q / 16383) * lado;
      V[i * 7 + k] = v;
      if (v < min[k]!) min[k] = v;
      if (v > max[k]!) max[k] = v;
    }
  }
  let q = 0;
  for (let i = 0, p = de + nv * 6; i < nv; i++) {
    q += (b[p + i]! << 24) >> 24;
    V[i * 7 + 6] = q / 63;
  }
  let topo = -1;
  for (let i = 0, p = de + nv * 7, n = nf * 3; i < n; i++) {
    const v = topo + 1 - (b[p + i]! | (b[p + n + i]! << 8) | (b[p + 2 * n + i]! << 16));
    I[i] = v;
    if (v > topo) topo = v;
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
    for (const k of [a, c, d]) {
      V[k + 3] = V[k + 3]! + x;
      V[k + 4] = V[k + 4]! + y;
      V[k + 5] = V[k + 5]! + z;
    }
  }
  for (let i = 3; i < V.length; i += 7) {
    const l = Math.hypot(V[i]!, V[i + 1]!, V[i + 2]!) || 1;
    V[i] = V[i]! / l;
    V[i + 1] = V[i + 1]! / l;
    V[i + 2] = V[i + 2]! / l;
  }
  return { V, I, min, max, centro: [(min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2] };
}

/** Distância até o primeiro toque do raio, ou 0 se passar direto. */
export function bate(m: Malha, o: Ponto, d: Ponto): number {
  let perto = -9;
  let longe = 99;
  for (let k = 0; k < 3; k++) {
    const u = (m.min[k]! - o[k]!) / d[k]!;
    const v = (m.max[k]! - o[k]!) / d[k]!;
    perto = Math.max(perto, Math.min(u, v));
    longe = Math.min(longe, Math.max(u, v));
  }
  if (perto > longe) return 0;
  const { V, I } = m;
  const [ox, oy, oz] = o;
  const [dx, dy, dz] = d;
  let t = 99;
  for (let i = 0; i < I.length; i += 3) {
    const p = I[i]! * 7;
    const q = I[i + 1]! * 7;
    const r = I[i + 2]! * 7;
    const ax = V[p]!;
    const ay = V[p + 1]!;
    const az = V[p + 2]!;
    const ex = V[q]! - ax;
    const ey = V[q + 1]! - ay;
    const ez = V[q + 2]! - az;
    const fx = V[r]! - ax;
    const fy = V[r + 1]! - ay;
    const fz = V[r + 2]! - az;
    const hx = dy * fz - dz * fy;
    const hy = dz * fx - dx * fz;
    const hz = dx * fy - dy * fx;
    const w = ex * hx + ey * hy + ez * hz;
    if (w < 1e-12) continue;
    const sx = ox - ax;
    const sy = oy - ay;
    const sz = oz - az;
    const u = sx * hx + sy * hy + sz * hz;
    if (u < 0 || u > w) continue;
    const gx = sy * ez - sz * ey;
    const gy = sz * ex - sx * ez;
    const gz = sx * ey - sy * ex;
    const v = dx * gx + dy * gy + dz * gz;
    if (v < 0 || u + v > w) continue;
    const k = (fx * gx + fy * gy + fz * gz) / w;
    if (k > 0 && k < t) t = k;
  }
  return t < 99 ? t : 0;
}

/** O ponto da pele mais perto deste. */
export function encosta(m: Malha, p: Ponto): Ponto {
  const { V } = m;
  let k = 0;
  let d = 9;
  for (let i = 0; i < V.length; i += 7) {
    const e = (V[i]! - p[0]) ** 2 + (V[i + 1]! - p[1]) ** 2 + (V[i + 2]! - p[2]) ** 2;
    if (e < d) {
      d = e;
      k = i;
    }
  }
  return [V[k]!, V[k + 1]!, V[k + 2]!];
}

/** O meio de uma parte da pele, escolhida por quem chama. */
export function meio(m: Malha, serve: (p: Ponto) => boolean): Ponto | null {
  const s: Ponto = [0, 0, 0];
  const dentro: Ponto[] = [];
  for (let i = 0; i < m.V.length; i += 7) {
    const p: Ponto = [m.V[i]!, m.V[i + 1]!, m.V[i + 2]!];
    if (!serve(p)) continue;
    dentro.push(p);
    for (let k = 0; k < 3; k++) s[k] = s[k]! + p[k]!;
  }
  if (!dentro.length) return null;
  const c = s.map((v) => v / dentro.length) as Ponto;
  // Só entre os da própria região: num braço, o mais perto do meio pode ser o tronco.
  let perto = dentro[0]!;
  let d = 9;
  for (const p of dentro) {
    const e = (p[0] - c[0]) ** 2 + (p[1] - c[1]) ** 2 + (p[2] - c[2]) ** 2;
    if (e < d) {
      d = e;
      perto = p;
    }
  }
  return perto;
}
