/** Do microfone para pedaços de até 15 segundos em 16 kHz, cortados no silêncio para não partir palavra. */
export const HZ = 16_000;
const CORTA_DEPOIS = 8 * HZ;
const NO_MAXIMO = 14.5 * HZ;
const QUIETO = 0.4 * HZ;
/** Abaixo disto ninguém está falando. */
const SILENCIO = 0.006;

export const volume = (s: Float32Array): number => {
  let t = 0;
  for (const x of s) t += x * x;
  return s.length ? Math.sqrt(t / s.length) : 0;
};

/** Média de cada janela: baixa a velocidade sem o chiado de pular amostra. Guarda o resto entre um bloco e outro. */
export class Reduz {
  #passo: number;
  #resta: number[] = [];
  #pos = 0;
  constructor(de: number) {
    this.#passo = de / HZ;
  }
  bloco(b: Float32Array): Float32Array {
    const x = [...this.#resta, ...b];
    const saida: number[] = [];
    while (this.#pos + this.#passo <= x.length) {
      const i = Math.floor(this.#pos);
      const f = Math.max(i + 1, Math.floor(this.#pos + this.#passo));
      let t = 0;
      for (let k = i; k < f; k++) t += x[k]!;
      saida.push(t / (f - i));
      this.#pos += this.#passo;
    }
    const fora = Math.floor(this.#pos);
    this.#resta = x.slice(fora);
    this.#pos -= fora;
    return Float32Array.from(saida);
  }
}

export interface PedacoDeSom { de_ms: number; som: Float32Array }
export class Cortador {
  #tem: Float32Array[] = [];
  #n = 0;
  #inicio = 0;
  #quieto = 0;
  #falou = false;
  /** Devolve um pedaço quando fecha um. Pedaço só de silêncio some aqui mesmo. */
  poe(b: Float32Array): PedacoDeSom | null {
    this.#tem.push(b);
    this.#n += b.length;
    if (volume(b) < SILENCIO) this.#quieto += b.length;
    else {
      this.#quieto = 0;
      this.#falou = true;
    }
    return (this.#n >= CORTA_DEPOIS && this.#quieto >= QUIETO) || this.#n >= NO_MAXIMO ? this.fecha() : null;
  }
  fecha(): PedacoDeSom | null {
    const som = new Float32Array(this.#n);
    let i = 0;
    for (const b of this.#tem) {
      som.set(b, i);
      i += b.length;
    }
    const p = this.#falou ? { de_ms: Math.round((this.#inicio / HZ) * 1000), som } : null;
    this.#inicio += this.#n;
    this.#tem = [];
    this.#n = 0;
    this.#quieto = 0;
    this.#falou = false;
    return p;
  }
}

/** WAV de um canal e 16 bits. */
export function wav(s: Float32Array): ArrayBuffer {
  const b = new ArrayBuffer(44 + s.length * 2);
  const v = new DataView(b);
  const letra = (o: number, t: string): void => [...t].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
  letra(0, 'RIFF');
  v.setUint32(4, 36 + s.length * 2, true);
  letra(8, 'WAVEfmt ');
  v.setUint32(16, 16, true);
  v.setUint16(20, 1, true);
  v.setUint16(22, 1, true);
  v.setUint32(24, HZ, true);
  v.setUint32(28, HZ * 2, true);
  v.setUint16(32, 2, true);
  v.setUint16(34, 16, true);
  letra(36, 'data');
  v.setUint32(40, s.length * 2, true);
  s.forEach((x, i) => v.setInt16(44 + i * 2, Math.max(-1, Math.min(1, x)) * 0x7fff, true));
  return b;
}
