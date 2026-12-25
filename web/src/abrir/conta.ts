/** A conta que o aparelho faz antes de abrir sem convite: barata para uma pessoa, cara para quem abriria mil. SHA-256
 *  escrito aqui porque o do navegador responde um por vez, e só existe em endereço com https. */
const K = new Uint32Array(64);
const H0 = new Uint32Array(8);
{
  // As constantes são a parte quebrada das raízes dos primeiros primos: calcular é mais curto do que copiar.
  const fracao = (x: number): number => ((x - Math.floor(x)) * 2 ** 32) | 0;
  for (let n = 2, i = 0; i < 64; n++) {
    let primo = true;
    for (let d = 2; d * d <= n; d++) if (n % d === 0) primo = false;
    if (!primo) continue;
    if (i < 8) H0[i] = fracao(Math.sqrt(n));
    K[i++] = fracao(Math.cbrt(n));
  }
}
const W = new Uint32Array(64);
const gira = (x: number, n: number): number => (x >>> n) | (x << (32 - n));

function bloco(h: Uint32Array, b: Uint8Array, de: number): void {
  for (let i = 0; i < 16; i++) W[i] = (b[de + i * 4]! << 24) | (b[de + i * 4 + 1]! << 16) | (b[de + i * 4 + 2]! << 8) | b[de + i * 4 + 3]!;
  for (let i = 16; i < 64; i++) {
    const [x, y] = [W[i - 15]!, W[i - 2]!];
    W[i] = W[i - 16]! + (gira(x, 7) ^ gira(x, 18) ^ (x >>> 3)) + W[i - 7]! + (gira(y, 17) ^ gira(y, 19) ^ (y >>> 10));
  }
  let a = h[0]!, c1 = h[1]!, c = h[2]!, d = h[3]!, e = h[4]!, f = h[5]!, g = h[6]!, z = h[7]!;
  for (let i = 0; i < 64; i++) {
    const t = (z + (gira(e, 6) ^ gira(e, 11) ^ gira(e, 25)) + ((e & f) ^ (~e & g)) + K[i]! + W[i]!) | 0;
    const u = ((gira(a, 2) ^ gira(a, 13) ^ gira(a, 22)) + ((a & c1) ^ (a & c) ^ (c1 & c))) | 0;
    z = g; g = f; f = e; e = (d + t) | 0; d = c; c = c1; c1 = a; a = (t + u) | 0;
  }
  h[0]! += a; h[1]! += c1; h[2]! += c; h[3]! += d; h[4]! += e; h[5]! += f; h[6]! += g; h[7]! += z;
}
/** As oito partes do resumo de um texto curto. */
export function sha256(t: string): Uint32Array {
  const b = new TextEncoder().encode(t);
  const cheio = new Uint8Array(Math.ceil((b.length + 9) / 64) * 64);
  cheio.set(b);
  cheio[b.length] = 0x80;
  new DataView(cheio.buffer).setUint32(cheio.length - 4, b.length * 8);
  const h = H0.slice();
  for (let i = 0; i < cheio.length; i += 64) bloco(h, cheio, i);
  return h;
}
export const serve = (sal: string, n: number, bits: number): boolean => Math.clz32(sha256(`${sal}:${n}`)[0]!) >= bits;

/** Procura em pedaços de 12 milésimos: a tela continua respondendo ao dedo. */
export async function resolve(sal: string, bits: number): Promise<number> {
  for (let n = 0; ; ) {
    const ate = performance.now() + 12;
    while (performance.now() < ate) for (let k = 0; k < 64; k++, n++) if (serve(sal, n, bits)) return n;
    await new Promise((r) => setTimeout(r));
  }
}
