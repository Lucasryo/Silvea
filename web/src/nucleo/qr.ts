/**
 * QR em bytes, correção M, versões 1 a 15 (até 412 letras). Feito aqui porque o endereço traz um segredo:
 * ele não pode passar por serviço de fora, e uma biblioteca pesaria mais que a tela.
 */
/** Por versão: letras de correção por bloco, blocos curtos, dados por bloco curto, blocos longos (um dado a mais). */
const V = [[10, 1, 16, 0], [16, 1, 28, 0], [26, 1, 44, 0], [18, 2, 32, 0], [24, 2, 43, 0], [16, 4, 27, 0], [18, 4, 31, 0], [22, 2, 38, 2], [22, 3, 36, 2], [26, 4, 43, 1], [30, 1, 50, 4], [22, 6, 36, 2], [22, 8, 37, 1], [24, 4, 40, 5], [24, 5, 41, 5]] as const;
const ALINHA = [[], [6, 18], [6, 22], [6, 26], [6, 30], [6, 34], [6, 22, 38], [6, 24, 42], [6, 26, 46], [6, 28, 50], [6, 30, 54], [6, 32, 58], [6, 34, 62], [6, 26, 46, 66], [6, 26, 48, 70]];

const EXP = new Uint8Array(512);
const LOG = new Uint8Array(256);
for (let i = 0, x = 1; i < 255; i++) {
  EXP[i] = EXP[i + 255] = x;
  LOG[x] = i;
  x = (x << 1) ^ (x & 128 ? 0x11d : 0);
}
const vezes = (a: number, b: number): number => (a && b ? EXP[LOG[a]! + LOG[b]!]! : 0);
function correcao(dados: number[], n: number): number[] {
  let g = [1];
  for (let i = 0; i < n; i++) g = [...g, 0].map((c, j) => c ^ (j ? vezes(g[j - 1]!, EXP[i]!) : 0));
  const r = [...dados, ...Array<number>(n).fill(0)];
  for (let i = 0; i < dados.length; i++) {
    const f = r[i]!;
    if (f) g.forEach((c, j) => (r[i + j]! ^= vezes(c, f)));
  }
  return r.slice(dados.length);
}

function letras(texto: string): { v: number; l: number[] } {
  const b = new TextEncoder().encode(texto);
  const v = V.findIndex(([, a, d, c], i) => a * d + c * (d + 1) >= b.length + (i < 9 ? 2 : 3)) + 1;
  if (!v) throw new Error('texto longo demais para o QR');
  const [ec, curtos, d, longos] = V[v - 1]!;
  const cabe = curtos * d + longos * (d + 1);
  const bits: number[] = [];
  const poe = (n: number, t: number): void => {
    for (let i = t - 1; i >= 0; i--) bits.push((n >> i) & 1);
  };
  poe(4, 4);
  poe(b.length, v < 10 ? 8 : 16);
  b.forEach((x) => poe(x, 8));
  poe(0, Math.min(4, cabe * 8 - bits.length));
  while (bits.length % 8) bits.push(0);
  const dados = Array.from({ length: bits.length / 8 }, (_, i) => parseInt(bits.slice(i * 8, i * 8 + 8).join(''), 2));
  for (let i = 0; dados.length < cabe; i++) dados.push(i % 2 ? 17 : 236);
  const blocos: number[][] = [];
  for (let i = 0, p = 0; i < curtos + longos; i++) blocos.push(dados.slice(p, (p += d + (i >= curtos ? 1 : 0))));
  const ecs = blocos.map((x) => correcao(x, ec));
  const l: number[] = [];
  for (let i = 0; i <= d; i++) for (const x of blocos) if (i < x.length) l.push(x[i]!);
  for (let i = 0; i < ec; i++) for (const x of ecs) l.push(x[i]!);
  return { v, l };
}
const MASCARA: ((l: number, c: number) => boolean)[] = [
  (l, c) => (l + c) % 2 === 0,
  (l) => l % 2 === 0,
  (_, c) => c % 3 === 0,
  (l, c) => (l + c) % 3 === 0,
  (l, c) => (Math.floor(l / 2) + Math.floor(c / 3)) % 2 === 0,
  (l, c) => ((l * c) % 2) + ((l * c) % 3) === 0,
  (l, c) => (((l * c) % 2) + ((l * c) % 3)) % 2 === 0,
  (l, c) => (((l + c) % 2) + ((l * c) % 3)) % 2 === 0,
];
/** Quanto menor, mais fácil de ler: evita filas longas, blocos cheios e desenho que imita o olho. */
function pena(m: boolean[][]): number {
  const n = m.length;
  let p = 0;
  let escuros = 0;
  for (const deitado of [true, false])
    for (let i = 0; i < n; i++) {
      const q = Array.from({ length: n }, (_, j) => (deitado ? m[i]![j]! : m[j]![i]!));
      const t = q.map(Number).join('');
      for (const x of t.match(/0{5,}|1{5,}/g) ?? []) p += x.length - 2;
      p += 40 * ((t.match(/(?=10111010000)/g) ?? []).length + (t.match(/(?=00001011101)/g) ?? []).length);
      if (deitado) escuros += q.filter(Boolean).length;
    }
  for (let i = 0; i + 1 < n; i++) for (let j = 0; j + 1 < n; j++) if (m[i]![j] === m[i]![j + 1] && m[i]![j] === m[i + 1]![j] && m[i]![j] === m[i + 1]![j + 1]) p += 3;
  return p + 10 * Math.floor(Math.abs((escuros * 20) / (n * n) - 10));
}
/** O quadro, linha por linha: verdadeiro é escuro. */
export function qr(texto: string): boolean[][] {
  const { v, l } = letras(texto);
  const n = 17 + 4 * v;
  const m: (boolean | undefined)[][] = Array.from({ length: n }, () => Array<boolean | undefined>(n).fill(undefined));
  const quadro = (y: number, x: number, r: number, cor: (d: number) => boolean): void => {
    for (let i = -r; i <= r; i++) for (let j = -r; j <= r; j++) if (m[y + i] && x + j >= 0 && x + j < n) m[y + i]![x + j] = cor(Math.max(Math.abs(i), Math.abs(j)));
  };
  for (const [y, x] of [[3, 3], [3, n - 4], [n - 4, 3]] as const) quadro(y, x, 4, (d) => d !== 2 && d !== 4);
  const a = ALINHA[v - 1]!;
  const fim = a[a.length - 1];
  for (const y of a) for (const x of a) if (!((y === 6 && x === 6) || (y === 6 && x === fim) || (y === fim && x === 6))) quadro(y, x, 2, (d) => d !== 1);
  for (let i = 8; i < n - 8; i++) m[6]![i] = m[i]![6] = i % 2 === 0;
  // Lugar do formato e da versão, guardado antes dos dados.
  const formato: [number, number][][] = Array.from({ length: 15 }, (_, i) => [
    i < 6 ? [i, 8] : i < 8 ? [i + 1, 8] : i === 8 ? [8, 7] : [8, 14 - i],
    i < 8 ? [8, n - 1 - i] : [n - 15 + i, 8],
  ]);
  formato.flat().forEach(([y, x]) => (m[y]![x] = false));
  m[n - 8]![8] = true;
  if (v > 6) {
    let r = v;
    for (let i = 0; i < 12; i++) r = (r << 1) ^ (r >> 11 ? 0x1f25 : 0);
    const bits = (v << 12) | r;
    for (let i = 0; i < 18; i++) m[Math.floor(i / 3)]![n - 11 + (i % 3)] = m[n - 11 + (i % 3)]![Math.floor(i / 3)] = Boolean((bits >> i) & 1);
  }
  const vagas: [number, number][] = [];
  for (let c = n - 1, sobe = true; c > 0; c -= 2, sobe = !sobe) {
    if (c === 6) c--;
    for (let i = 0; i < n; i++) for (const x of [c, c - 1]) if (m[sobe ? n - 1 - i : i]![x] === undefined) vagas.push([sobe ? n - 1 - i : i, x]);
  }
  const prontos = MASCARA.map((f, k) => {
    const q = m.map((x) => x.map(Boolean));
    vagas.forEach(([y, x], i) => (q[y]![x] = Boolean(((l[i >> 3] ?? 0) >> (7 - (i & 7))) & 1) !== f(y, x)));
    // Correção M é 00, então o formato é só a máscara.
    let r = k;
    for (let i = 0; i < 10; i++) r = (r << 1) ^ (r >> 9 ? 0x537 : 0);
    const bits = ((k << 10) | r) ^ 0x5412;
    formato.forEach((onde, i) => onde.forEach(([y, x]) => (q[y]![x] = Boolean((bits >> i) & 1))));
    return { q, p: pena(q) };
  });
  return prontos.reduce((a, b) => (b.p < a.p ? b : a)).q;
}
/** O caminho de um SVG de lado `n`. */
export const desenhoQr = (m: boolean[][]): string => m.map((l, y) => l.map((c, x) => (c ? `M${x} ${y}h1v1h-1z` : '')).join('')).join('');
