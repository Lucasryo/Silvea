import { ErroApi } from '../nucleo/api';
import { pega } from '../nucleo/envio';
import { decodifica, type Quadro } from './decodifica';
import type { Imagem } from './tipos';

/** Quanto se guarda aberto na memória, por imagem. Um filme longo entra e sai em volta do ponto que está na tela. */
const NA_MAO = 180 * 1024 * 1024;
/** Quanto pedir de uma vez: poucas idas, e ainda assim o primeiro quadro chega logo. */
const DE_UMA_VEZ = 2 * 1024 * 1024;

const peso = (q: Quadro): number => (q.dados instanceof Uint8Array ? q.dados.length : q.w * q.h * 4);

/** Os quadros de uma imagem, buscados aos poucos: do servidor só vem o pedaço do arquivo que vai aparecer. */
export class Quadros {
  readonly i: Imagem;
  readonly n: number;
  /** Quais já estão na mão. A tela desenha isto embaixo da gota do filme. */
  readonly tem: Uint8Array;
  #q = new Map<number, Quadro>();
  #indo = new Map<number, Promise<void>>();
  #cores: Promise<Uint8Array[]> | undefined;
  #pesa = 0;
  #morto = false;
  /** Passou para outra imagem: o que ainda descia desta para, e a internet fica para a que está na tela. */
  #corta = new AbortController();
  aoChegar: (() => void) | undefined;

  constructor(i: Imagem) {
    this.i = i;
    this.n = i.formato === 'dicom' ? Math.max(1, i.quadros) : 1;
    this.tem = new Uint8Array(this.n);
  }
  ja(n: number): Quadro | undefined {
    return this.#q.get(n);
  }
  async #bytes(de?: number, n?: number): Promise<Uint8Array> {
    const { blob } = await pega(`/imagens/instancias/${this.i.id}/arquivo${de === undefined ? '' : `?de=${de}&n=${n}`}`, undefined, {}, this.#corta.signal);
    return new Uint8Array(await blob.arrayBuffer());
  }
  #lugar(n: number): [number, number][] {
    const d = this.i.dados;
    return d.pixels ? [[d.pixels[0] + n * d.pixels[1], d.pixels[1]]] : (d.partes?.[n] ?? []);
  }
  async quadro(n: number): Promise<Quadro> {
    const ja = this.#q.get(n);
    if (ja) return ja;
    await (this.#indo.get(n) ?? this.#traz(n));
    const q = this.#q.get(n);
    if (!q) throw new ErroApi(0, 'imagem', 'Esta imagem não abriu. Tente de novo.');
    return q;
  }
  /** Vai trazendo o filme à frente do que está passando. */
  adianta(n: number, quantos: number): void {
    for (let k = 1; k <= quantos; k++) {
      const x = (n + k) % this.n;
      if (!this.#q.has(x) && !this.#indo.has(x)) {
        if (this.#indo.size < 60) this.#traz(x).catch(() => {});
        return;
      }
    }
  }
  #traz(n: number): Promise<void> {
    if (this.i.formato !== 'dicom') return this.#poeEmCurso([n], this.#figura());
    // Os vizinhos moram ao lado no arquivo: vêm na mesma viagem enquanto couberem.
    const quais = [n];
    const p = this.#lugar(n);
    if (!p.length) return Promise.reject(new ErroApi(0, 'imagem', 'Este quadro não veio do aparelho.'));
    const comeco = p[0]![0];
    let fim = p.at(-1)![0] + p.at(-1)![1];
    for (let k = n + 1; k < this.n && !this.#q.has(k) && !this.#indo.has(k); k++) {
      const l = this.#lugar(k), z = l.at(-1);
      if (!z || l[0]![0] < fim || z[0] + z[1] - comeco > DE_UMA_VEZ) break;
      fim = z[0] + z[1];
      quais.push(k);
    }
    return this.#poeEmCurso(quais, this.#varios(quais, comeco, fim));
  }
  #poeEmCurso(quais: number[], p: Promise<void>): Promise<void> {
    const limpo = p.finally(() => quais.forEach((k) => this.#indo.delete(k)));
    quais.forEach((k) => this.#indo.set(k, limpo));
    return limpo;
  }
  async #varios(quais: number[], comeco: number, fim: number): Promise<void> {
    const d = this.i.dados;
    if (d.paleta) this.#cores ??= Promise.all(d.paleta.onde.map(([o, l]) => this.#bytes(o, l)));
    const [b, cores] = await Promise.all([this.#bytes(comeco, fim - comeco), this.#cores ?? []]);
    for (const n of quais) {
      const p = this.#lugar(n).map(([o, l]) => b.subarray(o - comeco, o - comeco + l));
      const um = p.length === 1 ? p[0]! : junta(p);
      this.#guarda(n, await decodifica(um, d, cores));
      if (this.#morto) return;
    }
  }
  /** Foto solta: o navegador abre. */
  async #figura(): Promise<void> {
    const i = await createImageBitmap(new Blob([(await this.#bytes()) as Uint8Array<ArrayBuffer>], { type: this.i.formato === 'png' ? 'image/png' : 'image/jpeg' }));
    this.#guarda(0, { w: i.width, h: i.height, tipo: 'cor', dados: i });
  }
  #guarda(n: number, q: Quadro): void {
    if (this.#morto) return;
    this.#q.set(n, q);
    this.tem[n] = 1;
    this.#pesa += peso(q);
    // Sai o que está mais longe do que acabou de chegar.
    while (this.#pesa > NA_MAO && this.#q.size > 2) {
      let longe = n;
      for (const k of this.#q.keys()) if (Math.abs(k - n) > Math.abs(longe - n)) longe = k;
      this.#larga(longe);
    }
    this.aoChegar?.();
  }
  #larga(n: number): void {
    const q = this.#q.get(n);
    if (!q) return;
    this.#pesa -= peso(q);
    if (!(q.dados instanceof Uint8Array)) q.dados.close();
    this.#q.delete(n);
    this.tem[n] = 0;
  }
  /** O arquivo como veio do aparelho, para abrir em outro programa. */
  async inteiro(): Promise<Uint8Array> {
    return this.#bytes();
  }
  larga(): void {
    this.#morto = true;
    this.#corta.abort();
    for (const n of [...this.#q.keys()]) this.#larga(n);
  }
}
function junta(p: Uint8Array[]): Uint8Array {
  const s = new Uint8Array(p.reduce((t, x) => t + x.length, 0));
  let o = 0;
  for (const x of p) {
    s.set(x, o);
    o += x.length;
  }
  return s;
}
