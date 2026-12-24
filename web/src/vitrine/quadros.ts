/**
 * Os quadros de cada peça e o caminho de um para o outro. Chegam num arquivo só, do mais espaçado ao mais fino, e só os vizinhos
 * do que se vê ficam abertos. O caminho diz quanto cada ponto da imagem anda até o quadro seguinte: é o que deixa a rolagem
 * lenta contínua, sem trocar de imagem à vista.
 */
/** De tantos em tantos fica um quadro sempre à mão: rolar depressa nunca acha o palco vazio. */
export const SALTO = 7;
/** Daqui para cima o número é de um caminho: `VAI + 3` leva do quadro 3 ao 4. */
export const VAI = 1000;

/** Os que já contam a cena inteira. */
export const largos = (n: number): number[] => Array.from({ length: n }, (_, i) => i).filter((i) => i % SALTO === 0 || i === n - 1);
/**
 * A ordem em que tudo viaja: os espaçados e depois um par atrás do outro, já com o caminho, a partir de onde quem vem pelo menu cai:
 * três para a frente, um para trás.
 * Assim, em rede lenta, o que a rolagem vai pedir chega antes dela. É a mesma de `ferramentas/vitrine_quadros.py`.
 */
export function ordem(n: number, comeca = 0): number[] {
  const frente = Array.from({ length: n - 1 - comeca }, (_, i) => comeca + i);
  const tras = Array.from({ length: comeca }, (_, i) => comeca - 1 - i);
  const pares: number[] = [];
  while (frente.length || tras.length) pares.push(...frente.splice(0, 3), ...tras.splice(0, 1));
  return [...new Set([...largos(n), ...pares.flatMap((i) => [i, i + 1, VAI + i])])];
}

/** Número, começo e fim no arquivo, e uma medida: do quadro, em que ponto da cena ele está; do caminho, o maior passo. */
export type Item = [id: number, de: number, ate: number, medida: number];
/** Lê o pacote enquanto ele chega. Cabeçalho: `SQ02`, quantos, e de cada um o número, o tamanho e a medida. */
export function leitor(abriu: (l: Item[]) => void, chegou: (id: number, b: Uint8Array<ArrayBuffer>) => void): (pedaco: Uint8Array) => void {
  let junto = new Uint8Array(0);
  let lista: Item[] | null = null;
  let tem = 0;
  let vez = 0;
  const cabe = (n: number): void => {
    if (junto.length >= n) return;
    const maior = new Uint8Array(n);
    maior.set(junto.subarray(0, tem));
    junto = maior;
  };
  return (p) => {
    cabe(tem + p.length);
    junto.set(p, tem);
    tem += p.length;
    if (!lista) {
      if (tem < 8) return;
      const v = new DataView(junto.buffer);
      if (v.getUint32(0) !== 0x53513032) throw new Error('quadros');
      const n = v.getUint32(4, true);
      let de = 8 + n * 12;
      if (tem < de) return;
      lista = Array.from({ length: n }, (_, k) => {
        const [id, t, medida] = [v.getUint32(8 + k * 12, true), v.getUint32(12 + k * 12, true), v.getFloat32(16 + k * 12, true)];
        de += t;
        return [id, de - t, de, medida];
      });
      cabe(de);
      abriu(lista);
    }
    for (; vez < lista.length && lista[vez]![2] <= tem; vez++) chegou(lista[vez]![0], junto.slice(lista[vez]![1], lista[vez]![2]));
  };
}

export interface Saida<B> { abre(b: Blob): Promise<B>; sobe(chave: string, b: B): void; desce(chave: string): void }
/** Os dois quadros vizinhos, quanto já passou de um para o outro e, se já chegou, o caminho entre eles. */
export interface Par { a: string; b: string; mix: number; vai?: string; passo?: number }

/** A fita de uma peça. `quer` diz onde a rolagem está; `par` devolve o que dá para mostrar agora. */
export class Fita<B> {
  private partes = new Map<number, Blob>();
  private lugar: number[] = [];
  private passo: number[] = [];
  private prontos = new Set<number>();
  private abrindo = new Set<number>();
  private vale = 0;
  private lendo: Promise<void> | null = null;
  constructor(readonly nome: string, private url: string, private s: Saida<B>, private cabem = 26) {}

  /** Baixa uma vez só. Se a rede cair no meio, a próxima chamada tenta de novo. */
  baixa(): Promise<void> {
    this.lendo ??= (async () => {
      const r = await fetch(this.url);
      if (!r.ok || !r.body) throw new Error('quadros');
      const le = leitor((l) => this.mapa(l), (i, b) => this.partes.set(i, new Blob([b], { type: 'image/webp' })));
      const fonte = r.body.getReader();
      for (let p = await fonte.read(); !p.done; p = await fonte.read()) le(p.value);
    })().catch((e: unknown) => {
      this.lendo = null;
      throw e;
    });
    return this.lendo;
  }
  private mapa(l: Item[]): void {
    for (const [id, , , m] of l) if (id < VAI) this.lugar[id] = m; else this.passo[id - VAI] = m;
  }
  /** Só para teste: um pacote inteiro já em mãos. */
  poe(p: Uint8Array): void {
    leitor((l) => this.mapa(l), (i, b) => this.partes.set(i, new Blob([b])))(p);
  }
  /** Do ponto da cena, de 0 a 1, para a conta dos quadros: onde a peça muda muito eles são mais juntos. */
  acha(u: number): number {
    const l = this.lugar;
    if (!l.length || u <= 0) return 0;
    let i = 1;
    while (i < l.length - 1 && l[i]! < u) i++;
    return i - 1 + Math.min(1, (u - l[i - 1]!) / (l[i]! - l[i - 1]!));
  }
  private lista(x: number, vai: number): number[] {
    const n = this.lugar.length;
    const [a, b] = [Math.floor(x), Math.ceil(x)];
    const s = vai < 0 ? -1 : 1;
    const perto = [1, 2, 3, 4, 5].flatMap((k) => (s > 0 ? [b + k, VAI + b + k - 1] : [a - k, VAI + a - k]));
    const volta = [1, 2].flatMap((k) => (s > 0 ? [a - k, VAI + a - k] : [b + k, VAI + b + k - 1]));
    const l = largos(n).sort((p, q) => Math.abs(p - x) - Math.abs(q - x));
    return [...new Set([a, b, VAI + a, ...l.slice(0, 2), ...perto, ...volta, ...l])].filter((i) => (i < VAI ? i >= 0 && i < n : i - VAI < n - 1));
  }
  quer(x: number, vai = 1): void {
    const l = this.lista(x, vai);
    for (const i of l) {
      if (this.abrindo.size >= 4) break;
      const p = this.partes.get(i);
      if (!p || this.prontos.has(i) || this.abrindo.has(i)) continue;
      this.abrindo.add(i);
      const vez = this.vale;
      this.s.abre(p).then((b) => {
        if (vez !== this.vale) return;
        this.s.sobe(`${this.nome}${i}`, b);
        this.prontos.add(i);
      }, () => void this.partes.delete(i)).finally(() => vez === this.vale && this.abrindo.delete(i));
    }
    if (this.prontos.size <= this.cabem) return;
    const longe = (i: number): number => Math.abs(i % VAI - x);
    const sobra = [...this.prontos].filter((i) => !l.includes(i)).sort((p, q) => longe(q) - longe(p));
    for (const i of sobra.slice(0, this.prontos.size - this.cabem)) this.tira(i);
  }
  private tira(i: number): void {
    this.prontos.delete(i);
    this.s.desce(`${this.nome}${i}`);
  }
  /** Dois vizinhos, um andando até o outro. Enquanto só há distantes, um se desfaz no outro: a cena segue andando, nunca espera. */
  par(x: number): Par | null {
    let [a, b] = [-1, VAI];
    for (const i of this.prontos) {
      if (i >= VAI) continue;
      if (i <= x && i > a) a = i;
      if (i >= x && i < b) b = i;
    }
    if (a < 0 && b === VAI) return null;
    if (a < 0) a = b;
    if (b === VAI) b = a;
    const r: Par = { a: `${this.nome}${a}`, b: `${this.nome}${b}`, mix: a === b ? 0 : (x - a) / (b - a) };
    return b - a === 1 && this.prontos.has(VAI + a) ? { ...r, vai: `${this.nome}${VAI + a}`, passo: this.passo[a]! } : r;
  }
  private pede(x: number): number[] {
    const a = Math.floor(x);
    return a === x ? [a] : [a, a + 1, VAI + a];
  }
  /** Já dá para mostrar este ponto inteiro, com o caminho? */
  cheia(x: number): boolean {
    return this.pede(x).every((i) => this.prontos.has(i));
  }
  /** O que este ponto pede já baixou? */
  veio(x: number): boolean {
    return this.lugar.length > 0 && this.pede(x).every((i) => this.partes.has(i));
  }
  /** Longe da vista: o arquivo fica, as imagens abertas saem da memória. */
  solta(): void {
    this.vale++;
    this.abrindo.clear();
    for (const i of [...this.prontos]) this.tira(i);
  }
}
