/** Os quadros de cada peça: chegam num arquivo só, do mais espaçado ao mais fino, e só os vizinhos do que se vê ficam abertos. */
export const TOTAL = 36;
/** De tantos em tantos fica um quadro sempre à mão: rolar depressa nunca acha o palco vazio. */
export const SALTO = 7;

/** A ordem em que os quadros viajam: primeiro os que já contam a cena inteira. É a mesma de `ferramentas/vitrine_quadros.py`. */
export function ordem(n = TOTAL): number[] {
  const largos = Array.from({ length: n }, (_, i) => i).filter((i) => i % SALTO === 0);
  return [...largos, ...Array.from({ length: n }, (_, i) => i).filter((i) => i % SALTO !== 0)];
}

/** Lê o pacote enquanto ele chega. Cabeçalho: `SQ01`, quantos, e de cada um o número e o tamanho. */
export function leitor(chegou: (i: number, b: Uint8Array<ArrayBuffer>) => void): (pedaco: Uint8Array) => void {
  let junto = new Uint8Array(0);
  let lista: [i: number, de: number, ate: number][] | null = null;
  let tem = 0;
  let vez = 0;
  const poe = (p: Uint8Array, cabe: number): void => {
    if (junto.length < cabe) {
      const maior = new Uint8Array(cabe);
      maior.set(junto.subarray(0, tem));
      junto = maior;
    }
    junto.set(p, tem);
    tem += p.length;
  };
  return (p) => {
    poe(p, Math.max(junto.length, tem + p.length));
    if (!lista) {
      if (tem < 8) return;
      const v = new DataView(junto.buffer);
      if (v.getUint32(0) !== 0x53513031) throw new Error('quadros');
      const n = v.getUint32(4, true);
      if (tem < 8 + n * 8) return;
      let de = 8 + n * 8;
      lista = Array.from({ length: n }, (_, k) => {
        const t = v.getUint32(12 + k * 8, true);
        const q: [number, number, number] = [v.getUint32(8 + k * 8, true), de, de + t];
        de += t;
        return q;
      });
      poe(new Uint8Array(0), Math.max(de, tem));
    }
    for (; vez < lista.length && lista[vez]![2] <= tem; vez++) chegou(lista[vez]![0], junto.slice(lista[vez]![1], lista[vez]![2]));
  };
}

export interface Saida<B> { abre(b: Blob): Promise<B>; sobe(chave: string, b: B): void; desce(chave: string): void }
export interface Par { a: string; b: string; mix: number }

/** A fita de uma peça. `quer` diz onde a rolagem está; `par` devolve o que dá para mostrar agora. */
export class Fita<B> {
  private partes: (Blob | undefined)[] = [];
  private prontos = new Set<number>();
  private abrindo = new Set<number>();
  private vale = 0;
  private lendo: Promise<void> | null = null;
  constructor(readonly nome: string, private url: string, private s: Saida<B>, private cabem = 16) {}

  /** Baixa uma vez só. Se a rede cair no meio, a próxima chamada tenta de novo. */
  baixa(): Promise<void> {
    this.lendo ??= (async () => {
      const r = await fetch(this.url);
      if (!r.ok || !r.body) throw new Error('quadros');
      const le = leitor((i, b) => (this.partes[i] = new Blob([b], { type: 'image/webp' })));
      const fonte = r.body.getReader();
      for (let p = await fonte.read(); !p.done; p = await fonte.read()) le(p.value);
    })().catch((e: unknown) => {
      this.lendo = null;
      throw e;
    });
    return this.lendo;
  }
  /** Só para teste: os quadros já em mãos. */
  poe(partes: Blob[]): void {
    this.partes = partes;
  }
  private lista(x: number, vai: number): number[] {
    const [a, b] = [Math.floor(x), Math.ceil(x)];
    const s = vai < 0 ? -1 : 1;
    const perto = [1, 2, 3, 4, 5].map((k) => (s > 0 ? b : a) + k * s);
    const volta = [1, 2].map((k) => (s > 0 ? a : b) - k * s);
    const largos = ordem().filter((i) => i % SALTO === 0).sort((p, q) => Math.abs(p - x) - Math.abs(q - x));
    return [...new Set([a, b, ...largos.slice(0, 2), ...perto, ...volta, ...largos])].filter((i) => i >= 0 && i < TOTAL);
  }
  quer(x: number, vai = 1): void {
    const l = this.lista(x, vai);
    for (const i of l) {
      if (this.abrindo.size >= 3) break;
      const p = this.partes[i];
      if (!p || this.prontos.has(i) || this.abrindo.has(i)) continue;
      this.abrindo.add(i);
      const vez = this.vale;
      this.s.abre(p).then((b) => {
        if (vez !== this.vale) return;
        this.s.sobe(`${this.nome}${i}`, b);
        this.prontos.add(i);
      }, () => { this.partes[i] = undefined; }).finally(() => vez === this.vale && this.abrindo.delete(i));
    }
    if (this.prontos.size <= this.cabem) return;
    const sobra = [...this.prontos].filter((i) => !l.includes(i)).sort((p, q) => Math.abs(q - x) - Math.abs(p - x));
    for (const i of sobra.slice(0, this.prontos.size - this.cabem)) this.tira(i);
  }
  private tira(i: number): void {
    this.prontos.delete(i);
    this.s.desce(`${this.nome}${i}`);
  }
  /** Dois quadros vizinhos se misturam; se só há um distante, mostra ele inteiro, sem fantasma. */
  par(x: number): Par | null {
    let [a, b] = [-1, TOTAL];
    for (const i of this.prontos) {
      if (i <= x && i > a) a = i;
      if (i >= x && i < b) b = i;
    }
    if (a < 0 && b === TOTAL) return null;
    if (a < 0) a = b;
    if (b === TOTAL) b = a;
    if (b - a > 1) a = b = x - a < b - x ? a : b;
    return { a: `${this.nome}${a}`, b: `${this.nome}${b}`, mix: a === b ? 0 : x - a };
  }
  /** Longe da vista: o arquivo fica, as imagens abertas saem da memória. */
  solta(): void {
    this.vale++;
    this.abrindo.clear();
    for (const i of [...this.prontos]) this.tira(i);
  }
}
