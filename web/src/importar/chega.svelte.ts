import { ErroApi, pede, recado } from '../nucleo/api';
import { envia } from '../nucleo/envio';
import { espera, pausa } from '../nucleo/espera';
import { uuid7 } from '../nucleo/id';
import type { Id } from '../nucleo/tipos';

interface Vez { id: Id; f: File; de: number }
interface Aceito { pedido: Id; id: Id; pedacos: number; lido: boolean }
const JUNTOS = 3;

/** Lixo que o computador põe sozinho dentro das pastas. */
const LIXO = /(^|\/)(\.DS_Store|Thumbs\.db|desktop\.ini|__MACOSX)(\/|$)/i;

/** Uma pasta solta na tela vem como árvore: aqui ela vira lista, com o caminho de cada arquivo. */
export async function doSolto(d: DataTransfer): Promise<{ caminho: string; f: File }[]> {
  // As entradas só existem durante o evento: pega todas antes de esperar qualquer coisa.
  const raizes = [...d.items].map((i) => i.webkitGetAsEntry?.()).filter((e): e is FileSystemEntry => Boolean(e));
  if (!raizes.length) return doCampo(d.files);
  const l: { caminho: string; f: File }[] = [];
  async function anda(e: FileSystemEntry): Promise<void> {
    if (e.isFile) {
      const f = await new Promise<File>((ok, nao) => (e as FileSystemFileEntry).file(ok, nao));
      return void l.push({ caminho: e.fullPath.replace(/^\//, ''), f });
    }
    const r = (e as FileSystemDirectoryEntry).createReader();
    // O navegador entrega de cem em cem.
    for (;;) {
      const p = await new Promise<FileSystemEntry[]>((ok, nao) => r.readEntries(ok, nao));
      if (!p.length) return;
      for (const x of p) await anda(x);
    }
  }
  for (const e of raizes) await anda(e);
  return l;
}
export const doCampo = (l: FileList | null): { caminho: string; f: File }[] => [...(l ?? [])].map((f) => ({ caminho: f.webkitRelativePath || f.name, f }));

/** O envio dos arquivos, em pedaços. Caiu a internet, espera e continua; soltou de novo, segue de onde parou. */
export class Chega {
  total = $state(0);
  foi = $state(0);
  indo = $state(0);
  erro = $state('');
  readonly parte = $derived(this.total ? Math.min(1, this.foi / this.total) : 0);
  #fila: Vez[] = [];
  #andando = new Map<Id, number>();
  #parou = false;
  readonly #m: () => Id;
  constructor(mudanca: () => Id) {
    this.#m = mudanca;
  }
  /** Diz ao servidor o que vem e manda tudo. Volta quando o último pedaço chegou. */
  async manda(l: { caminho: string; f: File }[]): Promise<void> {
    const vale = l.filter((x) => x.f.size && !LIXO.test(x.caminho));
    this.erro = '';
    const m = this.#m();
    let por = 4 << 20;
    let pedaco = 1 << 20;
    for (let i = 0; i < vale.length; i += 500) {
      const leva = vale.slice(i, i + 500).map((x) => ({ ...x, id: uuid7() }));
      const r = await pede<{ arquivos: Aceito[]; pedaco: number; por_envio: number }>('POST', `/mudancas/${m}/arquivos`, { arquivos: leva.map((x) => ({ id: x.id, caminho: x.caminho, tamanho: x.f.size })) }, { repete: true });
      [por, pedaco] = [r.por_envio, r.pedaco];
      for (const a of r.arquivos) {
        const f = leva.find((x) => x.id === a.pedido)!.f;
        const de = Math.min(f.size, a.pedacos * pedaco);
        if (a.lido || de >= f.size) continue;
        this.#fila.push({ id: a.id, f, de });
        this.total += f.size - de;
      }
    }
    await Promise.all(Array.from({ length: JUNTOS }, () => this.#trabalha(m, por, pedaco)));
  }
  para(): void {
    this.#parou = true;
  }
  #conta(id: Id, n: number): void {
    this.foi += n - (this.#andando.get(id) ?? 0);
    this.#andando.set(id, n);
  }
  async #trabalha(m: Id, por: number, pedaco: number): Promise<void> {
    for (let v = this.#fila.shift(); v && !this.#parou && !this.erro; v = this.#fila.shift()) {
      this.indo++;
      const { id, f, de } = v;
      try {
        for (let i = de; i < f.size && !this.#parou; i += por) await this.#pedaco(m, id, f, i, Math.min(f.size, i + por), de, pedaco);
      } catch (e) {
        this.erro = `${f.name}: ${recado(e)}`;
      }
      this.#andando.delete(id);
      this.indo--;
    }
  }
  async #pedaco(m: Id, id: Id, f: File, i: number, ate: number, de: number, pedaco: number): Promise<void> {
    for (let vez = 0; ; vez++) {
      try {
        await envia(`/mudancas/${m}/enviar?arquivo=${id}&n=${i / pedaco}`, f.slice(i, ate), (p) => this.#conta(id, i - de + (ate - i) * p));
        return this.#conta(id, ate - de);
      } catch (e) {
        // Só insiste no que passa sozinho: internet que caiu ou servidor cheio.
        const passa = e instanceof ErroApi && (e.status === 0 || e.status >= 500 || e.status === 429);
        if (!passa || vez > 7 || this.#parou) throw e;
        await pausa(espera(vez, 700, 15_000));
      }
    }
  }
}
