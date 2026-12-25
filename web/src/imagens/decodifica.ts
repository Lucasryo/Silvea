import type { Dados } from './tipos';

/**
 * Do byte do aparelho ao ponto na tela. `cinza` guarda um ou dois bytes por ponto, do jeito que veio, e o brilho é
 * conta da placa de vídeo. `cor` já sai pronta, em RGBA.
 */
export type Quadro = { w: number; h: number } & ({ tipo: 'cinza'; bytes: 1 | 2; dados: Uint8Array } | { tipo: 'cor'; dados: Uint8Array | ImageBitmap });

const RLE = '1.2.840.10008.1.2.5';
const JPEGS = ['1.2.840.10008.1.2.4.50'];
const SEM_PERDA = ['1.2.840.10008.1.2.4.57', '1.2.840.10008.1.2.4.70'];
/** Um arquivo que diz ser enorme não derruba o navegador de quem atende. */
const MAIOR = 60_000_000;

/** RLE do DICOM: até quinze trechos, um para cada byte de cada cor, do mais pesado para o mais leve. */
export function deRle(b: Uint8Array, pontos: number, amostras: number, bytes: number): Uint8Array {
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  if (b.length < 64) throw new Error('rle');
  const n = v.getUint32(0, true);
  if (n !== amostras * bytes) throw new Error('rle');
  const saiu = new Uint8Array(pontos * amostras * bytes);
  for (let s = 0; s < n; s++) {
    let i = v.getUint32(4 + 4 * s, true);
    const fim = s + 1 < n ? v.getUint32(8 + 4 * s, true) : b.length;
    // Sai com o byte leve na frente e as cores juntas, como a imagem sem compressão.
    let o = Math.floor(s / bytes) * bytes + (bytes - 1 - (s % bytes));
    const passo = amostras * bytes, para = saiu.length;
    while (i < fim && i < b.length && o < para) {
      const c = (b[i++]! << 24) >> 24;
      if (c >= 0) for (let k = 0; k <= c && o < para; k++, o += passo) saiu[o] = b[i++] ?? 0;
      else if (c !== -128) {
        const x = b[i++] ?? 0;
        for (let k = 0; k <= -c && o < para; k++, o += passo) saiu[o] = x;
      }
    }
  }
  return saiu;
}

/**
 * JPEG sem perda (o processo 14 da norma), que muito raio-x usa: cada ponto é a diferença para o vizinho. Lê de 2 a 16
 * bits e devolve dois bytes por ponto, ou um quando cabe.
 */
export function deSemPerda(b: Uint8Array): { w: number; h: number; amostras: number; bits: number; dados: Uint8Array } {
  const torto = (): never => {
    throw new Error('jpeg');
  };
  const par = (i: number): number => ((b[i] ?? 0) << 8) | (b[i + 1] ?? 0);
  if (par(0) !== 0xffd8) torto();
  let i = 2, w = 0, h = 0, bits = 0, amostras = 0, passoDeVolta = 0;
  /** Por tabela: comprimento do código e valor, achados pelos dezesseis bits seguintes. */
  const tabelas: { max: Int32Array; de: Int32Array; min: Int32Array; v: Uint8Array }[] = [];
  let quais: number[] = [], conta = 1, desce = 0;
  for (;;) {
    while (i < b.length && b[i] === 0xff && b[i + 1] === 0xff) i++;
    if (b[i] !== 0xff || i + 4 > b.length) torto();
    const m = b[i + 1]!, n = par(i + 2), p = i + 4, fim = i + 2 + n;
    if (n < 2 || fim > b.length) torto();
    if (m === 0xc3) {
      bits = b[p]!;
      h = par(p + 1);
      w = par(p + 3);
      amostras = b[p + 5]!;
      for (let k = 0; k < amostras; k++) if (b[p + 7 + 3 * k] !== 0x11) torto();
    } else if (m >= 0xc0 && m <= 0xcf && m !== 0xc4 && m !== 0xc8 && m !== 0xcc) torto();
    else if (m === 0xc4) {
      for (let q = p; q + 17 <= fim; ) {
        const id = b[q]! & 15, tam = b.subarray(q + 1, q + 17), t = tam.reduce((a, x) => a + x, 0);
        const max = new Int32Array(18).fill(-1), min = new Int32Array(18), de = new Int32Array(18);
        let c = 0, k = 0;
        for (let l = 1; l <= 16; l++) {
          de[l] = k;
          min[l] = c;
          c += tam[l - 1]!;
          k += tam[l - 1]!;
          if (tam[l - 1]) max[l] = c - 1;
          c <<= 1;
        }
        tabelas[id] = { max, min, de, v: b.subarray(q + 17, q + 17 + t) };
        q += 17 + t;
      }
    } else if (m === 0xdd) passoDeVolta = par(p);
    else if (m === 0xda) {
      if (b[p] !== amostras) torto();
      quais = Array.from({ length: amostras }, (_, k) => b[p + 2 + 2 * k]! >> 4);
      conta = b[p + 1 + 2 * amostras]!;
      desce = b[p + 3 + 2 * amostras]! & 15;
      i = fim;
      break;
    }
    i = fim;
  }
  if (!w || !h || bits < 2 || bits > 16 || !(amostras === 1 || amostras === 3) || conta < 1 || conta > 7 || w * h * amostras > MAIOR || quais.some((q) => !tabelas[q])) torto();
  let guarda = 0, tem = 0;
  const enche = (): void => {
    while (tem <= 16) {
      let x = b[i] ?? 0;
      if (x === 0xff) {
        // Depois de 0xFF vem um zero de enchimento. Outra coisa é marca, e daí em diante só zeros.
        if (b[i + 1] === 0) i += 2;
        else x = 0;
      } else i++;
      guarda = ((guarda << 8) | x) & 0xffffff;
      tem += 8;
    }
  };
  const pega = (n: number): number => {
    if (!n) return 0;
    enche();
    tem -= n;
    return (guarda >> tem) & ((1 << n) - 1);
  };
  const diferenca = (t: (typeof tabelas)[number]): number => {
    enche();
    let c = 0, l = 1;
    for (; l <= 16; l++) {
      c = (guarda >> (tem - l)) & ((1 << l) - 1);
      if (c <= t.max[l]!) break;
    }
    if (l > 16) torto();
    tem -= l;
    const s = t.v[t.de[l]! + c - t.min[l]!] ?? torto();
    if (!s) return 0;
    if (s === 16) return 32768;
    const x = pega(s);
    return x < 1 << (s - 1) ? x - (1 << s) + 1 : x;
  };
  const linha = w * amostras, saiu = new Uint16Array(linha * h), meio = 1 << (bits - desce - 1);
  let nova = true, falta = passoDeVolta;
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      if (passoDeVolta && !falta) {
        // Recomeço: joga fora os bits que sobraram e pula a marca.
        guarda = tem = 0;
        while (i + 1 < b.length && !(b[i] === 0xff && b[i + 1]! >= 0xd0 && b[i + 1]! <= 0xd7)) i++;
        i += 2;
        falta = passoDeVolta;
        nova = true;
      }
      falta--;
      for (let k = 0; k < amostras; k++) {
        const o = y * linha + x * amostras + k;
        let p: number;
        if (nova) p = meio;
        else if (!y) p = saiu[o - amostras]!;
        else if (!x) p = saiu[o - linha]!;
        else {
          const a = saiu[o - amostras]!, c = saiu[o - linha]!, d = saiu[o - linha - amostras]!;
          p = conta === 1 ? a : conta === 2 ? c : conta === 3 ? d : conta === 4 ? a + c - d : conta === 5 ? a + ((c - d) >> 1) : conta === 6 ? c + ((a - d) >> 1) : (a + c) >> 1;
        }
        saiu[o] = p + diferenca(tabelas[quais[k]!]!);
      }
      nova = false;
    }
  if (desce) for (let o = 0; o < saiu.length; o++) saiu[o] = saiu[o]! << desce;
  return { w, h, amostras, bits, dados: bits > 8 ? new Uint8Array(saiu.buffer) : Uint8Array.from(saiu) };
}

const prende = (v: number): number => (v < 0 ? 0 : v > 255 ? 255 : v);
/** Cor do aparelho para RGBA: três cores juntas ou uma depois da outra, em RGB ou em YCbCr. */
export function deCor(b: Uint8Array, d: Dados): Uint8Array {
  const n = d.linhas! * d.colunas!, s = new Uint8Array(n * 4), ybr = d.foto?.startsWith('YBR');
  const meio = d.foto === 'YBR_FULL_422' && b.length < n * 3;
  for (let i = 0; i < n; i++) {
    let x: number, y: number, z: number;
    if (meio) {
      // Dois pontos dividem a mesma cor: Y Y Cb Cr.
      const q = (i >> 1) * 4;
      [x, y, z] = [b[q + (i & 1)]!, b[q + 2]!, b[q + 3]!];
    } else [x, y, z] = d.planar ? [b[i]!, b[n + i]!, b[2 * n + i]!] : [b[3 * i]!, b[3 * i + 1]!, b[3 * i + 2]!];
    if (ybr) [x, y, z] = [prende(x + 1.402 * (z - 128)), prende(x - 0.344136 * (y - 128) - 0.714136 * (z - 128)), prende(x + 1.772 * (y - 128))];
    s[4 * i] = x;
    s[4 * i + 1] = y;
    s[4 * i + 2] = z;
    s[4 * i + 3] = 255;
  }
  return s;
}
/** Cada ponto é o número de uma cor na tabela que veio junto. */
export function daPaleta(b: Uint8Array, d: Dados, cores: Uint8Array[]): Uint8Array {
  const n = d.linhas! * d.colunas!, s = new Uint8Array(n * 4), p = d.paleta!, largo = d.bits === 16;
  const conta = p.conta || 65536, dois = p.bits > 8 || cores[0]!.length >= conta * 2;
  for (let i = 0; i < n; i++) {
    const v = largo ? b[2 * i]! | (b[2 * i + 1]! << 8) : b[i]!;
    const k = Math.max(0, Math.min(conta - 1, v - p.primeiro));
    for (let c = 0; c < 3; c++) s[4 * i + c] = dois ? cores[c]![2 * k + 1]! : cores[c]![k]!;
    s[4 * i + 3] = 255;
  }
  return s;
}
/** Alguns aparelhos usam os bits que sobram para outra coisa. Eles saem, e o sinal, quando há, enche o espaço. */
export function limpa(b: Uint8Array, d: Dados): Uint8Array {
  const g = d.guardados ?? d.bits ?? 8, bits = d.bits ?? 8;
  if (g >= bits || bits !== 16) return b;
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength), desce = Math.max(0, (d.alto ?? g - 1) - g + 1), s = new Int16Array(b.length >> 1);
  for (let i = 0; i < s.length; i++) {
    let x = (v.getUint16(2 * i, true) >> desce) & ((1 << g) - 1);
    if (d.sinal && x >> (g - 1)) x -= 1 << g;
    s[i] = x;
  }
  return new Uint8Array(s.buffer);
}
/** O navegador entende JPEG como YCbCr quando ninguém diz nada. O aparelho disse RGB: a marca da Adobe avisa. */
export function dizQueERgb(b: Uint8Array): Uint8Array {
  const marca = [0xff, 0xee, 0, 14, 0x41, 0x64, 0x6f, 0x62, 0x65, 0, 100, 0, 0, 0, 0, 0];
  const s = new Uint8Array(b.length + marca.length);
  s.set(b.subarray(0, 2));
  s.set(marca, 2);
  s.set(b.subarray(2), 2 + marca.length);
  return s;
}
const temMarca = (b: Uint8Array, m: number): boolean => {
  for (let i = 2; i + 4 < b.length && b[i] === 0xff && b[i + 1] !== 0xda; i += 2 + ((b[i + 2]! << 8) | b[i + 3]!)) if (b[i + 1] === m) return true;
  return false;
};

let folha: HTMLCanvasElement | undefined;
/** Os pontos de uma figura que o navegador abriu. */
export function pontosDe(i: ImageBitmap): Uint8Array {
  folha ??= document.createElement('canvas');
  [folha.width, folha.height] = [i.width, i.height];
  const c = folha.getContext('2d', { willReadFrequently: true })!;
  c.drawImage(i, 0, 0);
  return new Uint8Array(c.getImageData(0, 0, i.width, i.height).data.buffer);
}

/** Um quadro inteiro. `cores` só existe quando a imagem usa tabela. */
export async function decodifica(b: Uint8Array, d: Dados, cores: Uint8Array[] = []): Promise<Quadro> {
  const w = d.colunas!, h = d.linhas!, bytes = (d.bits ?? 8) > 8 ? 2 : 1, amostras = d.amostras ?? 1;
  if (w * h > MAIOR) throw new Error('grande');
  let e = d;
  if (JPEGS.includes(d.sintaxe ?? '')) {
    const rgb = d.foto === 'RGB' && !temMarca(b, 0xee);
    const i = await createImageBitmap(new Blob([(rgb ? dizQueERgb(b) : b) as Uint8Array<ArrayBuffer>], { type: 'image/jpeg' }), { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
    if (amostras === 3) return { w: i.width, h: i.height, tipo: 'cor', dados: i };
    // Cinza volta a ser número: o brilho e a média dentro da elipse precisam dele.
    const [w, h] = [i.width, i.height], c = pontosDe(i), g = new Uint8Array(w * h);
    for (let k = 0; k < g.length; k++) g[k] = c[4 * k]!;
    i.close();
    return { w, h, tipo: 'cinza', bytes: 1, dados: g };
  }
  if (SEM_PERDA.includes(d.sintaxe ?? '')) {
    const j = deSemPerda(b);
    if (j.w !== w || j.h !== h || j.amostras !== amostras) throw new Error('jpeg');
    b = j.dados;
    if (amostras === 3) e = { ...d, planar: false };
    if (amostras === 1 && bytes === 2 && j.bits <= 8) b = new Uint8Array(Uint16Array.from(b).buffer);
  } else if (d.sintaxe === RLE) {
    b = deRle(b, w * h, amostras, bytes);
    e = { ...d, planar: false };
  }
  if (d.foto === 'PALETTE COLOR' && d.paleta && cores.length === 3) return { w, h, tipo: 'cor', dados: daPaleta(b, e, cores) };
  if (amostras === 3) return { w, h, tipo: 'cor', dados: deCor(b, e) };
  if (b.length < w * h * bytes) throw new Error('curto');
  return { w, h, tipo: 'cinza', bytes, dados: limpa(b, d) };
}

/** O valor de um ponto, já na régua do aparelho. Na imagem colorida, o brilho. */
export function valorEm(q: Quadro, d: Dados, i: number): number {
  if (q.tipo === 'cor') return q.dados instanceof Uint8Array ? 0.299 * q.dados[4 * i]! + 0.587 * q.dados[4 * i + 1]! + 0.114 * q.dados[4 * i + 2]! : NaN;
  const cru = q.bytes === 1 ? q.dados[i]! : q.dados[2 * i]! | (q.dados[2 * i + 1]! << 8);
  const v = d.sinal && cru >> (q.bytes * 8 - 1) ? cru - (1 << (q.bytes * 8)) : cru;
  return v * (d.vezes ?? 1) + (d.mais ?? 0);
}
/** O menor e o maior valor, sem os fiapos das pontas. Com mil amostras já dá para ver a imagem. */
export function faixa(q: Quadro, d: Dados): [number, number] | null {
  if (q.tipo === 'cor') return null;
  const n = q.w * q.h, passo = Math.max(1, Math.floor(n / 20_000)), v: number[] = [];
  for (let i = 0; i < n; i += passo) v.push(valorEm(q, d, i));
  v.sort((a, b) => a - b);
  return [v[Math.floor(v.length * 0.005)]!, v[Math.min(v.length - 1, Math.ceil(v.length * 0.995))]!];
}
/** Média e desvio dentro da elipse que cabe entre dois cantos. */
export function dentroDaElipse(q: Quadro, d: Dados, a: [number, number], b: [number, number]): { media: number; desvio: number } | null {
  if (q.tipo === 'cor' && !(q.dados instanceof Uint8Array)) q = { ...q, dados: pontosDe(q.dados) };
  const [cx, cy, rx, ry] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, Math.abs(b[0] - a[0]) / 2, Math.abs(b[1] - a[1]) / 2];
  if (rx < 1 || ry < 1) return null;
  let n = 0, s = 0, s2 = 0;
  for (let y = Math.max(0, Math.floor(cy - ry)); y < Math.min(q.h, cy + ry); y++)
    for (let x = Math.max(0, Math.floor(cx - rx)); x < Math.min(q.w, cx + rx); x++) {
      if (((x + 0.5 - cx) / rx) ** 2 + ((y + 0.5 - cy) / ry) ** 2 > 1) continue;
      const v = valorEm(q, d, y * q.w + x);
      n++;
      s += v;
      s2 += v * v;
    }
  return n ? { media: s / n, desvio: Math.sqrt(Math.max(0, s2 / n - (s / n) ** 2)) } : null;
}
