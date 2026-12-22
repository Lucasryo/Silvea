import type { Ponto } from './dados';
/** Matrizes 4 por 4, coluna a coluna, como a placa de vídeo quer. */
export type M4 = Float32Array<ArrayBuffer>;
const nova = (...v: number[]): M4 => new Float32Array(v);

export function mul(a: M4, b: M4): M4 {
  const o = new Float32Array(16);
  for (let c = 0; c < 4; c++) {
    for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r]! * b[c * 4]! + a[4 + r]! * b[c * 4 + 1]! + a[8 + r]! * b[c * 4 + 2]! + a[12 + r]! * b[c * 4 + 3]!;
  }
  return o;
}
export function persp(fov: number, asp: number, n: number, f: number): M4 {
  const t = 1 / Math.tan(fov / 2);
  return nova(t / asp, 0, 0, 0, 0, t, 0, 0, 0, 0, (f + n) / (n - f), -1, 0, 0, (2 * f * n) / (n - f), 0);
}
export const move = (x: number, y: number, z: number): M4 => nova(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1);
export function giraY(a: number): M4 {
  const c = Math.cos(a);
  const s = Math.sin(a);
  return nova(c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1);
}
export function giraX(a: number): M4 {
  const c = Math.cos(a);
  const s = Math.sin(a);
  return nova(1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1);
}
export const escala = (e: number): M4 => nova(e, 0, 0, 0, 0, e, 0, 0, 0, 0, e, 0, 0, 0, 0, 1);
export function poe(m: M4, x: number, y: number, z: number): [number, number, number, number] {
  return [0, 1, 2, 3].map((r) => m[r]! * x + m[4 + r]! * y + m[8 + r]! * z + m[12 + r]!) as [number, number, number, number];
}
/** Desfaz uma matriz que só gira e anda. */
export function volta(m: M4, x: number, y: number, z: number): Ponto {
  const a = x - m[12]!;
  const b = y - m[13]!;
  const c = z - m[14]!;
  return [0, 4, 8].map((k) => m[k]! * a + m[k + 1]! * b + m[k + 2]! * c) as Ponto;
}
