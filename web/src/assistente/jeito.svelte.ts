import { le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import type { Id } from '../nucleo/tipos';
import type { Atalho } from './atalhos';
import type { Fundo } from './fundo';

export interface DoServidor { versao: number; fundo: Fundo; chama: string; antes: boolean; atalhos: Atalho[] }
const NOVO: DoServidor = { versao: 0, fundo: 'dia', chama: '', antes: false, atalhos: [] };

/** O Assistente do jeito de cada pessoa. Mora no servidor: vale no computador e no celular dela. */
class Jeito {
  v = $state.raw<DoServidor>(NOVO);
  carregou = $state(false);
  #dono: Id = '';
  #indo: Promise<void> | null = null;
  #vez = 0;
  #fila: Promise<unknown> = Promise.resolve();

  /** Enquanto não se sabe o que ela prefere, a Silvea confere antes. */
  get antes(): boolean {
    return !this.carregou || this.v.antes;
  }
  comeca(eu: Id): void {
    if (this.#dono === eu) return;
    this.#dono = eu;
    this.v = NOVO;
    this.carregou = false;
    this.#indo = null;
    this.#vez++;
  }
  abre(): Promise<void> {
    if (this.carregou) return Promise.resolve();
    return (this.#indo ??= this.#busca().finally(() => (this.#indo = null)));
  }
  async #busca(): Promise<void> {
    const eu = this.#dono;
    const r = await le<DoServidor>('/assistente/jeito').catch(() => null);
    if (!r || this.#dono !== eu) return;
    this.v = r;
    this.carregou = true;
  }
  /** Muda na hora e guarda por trás. `dito` é o recado, com Desfazer. */
  async muda(parte: Partial<Omit<DoServidor, 'versao'>>, dito = ''): Promise<void> {
    await this.abre();
    if (!this.carregou) return avisos.ruim('Não consegui guardar. Confira a internet e tente de novo.');
    const era = this.v, eu = this.#dono, vez = ++this.#vez;
    this.v = { ...era, ...parte };
    if (dito) avisos.mostra(dito, () => void this.muda(Object.fromEntries(Object.keys(parte).map((k) => [k, era[k as keyof DoServidor]]))));
    const minha = this.#fila.then(async () => {
      // Mudou de novo enquanto esperava: a última leva tudo.
      if (this.#vez !== vez || this.#dono !== eu) return;
      try {
        const { versao } = await pede<DoServidor>('PUT', '/assistente/jeito', this.v);
        if (this.#dono === eu) this.v = { ...this.v, versao };
      } catch (e) {
        avisos.ruim(recado(e));
        if (this.#dono === eu) await this.#busca();
      }
    });
    this.#fila = minha;
    await minha;
  }
}
export const jeito = new Jeito();
