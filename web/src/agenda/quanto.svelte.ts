import { SvelteMap } from 'svelte/reactivity';
import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Dia, Id } from '../nucleo/tipos';
import type { Precos } from './servico';

const VALE = 60_000;
/** A tabela de preços de quem paga: particular ou um convênio, no dia. Só para quem vê dinheiro. */
class Quanto {
  #m = new SvelteMap<string, Precos>();
  #quando = new Map<string, number>();
  readonly ve = (): boolean => (['ReceberNoBalcao', 'VerFinanceiro', 'VenderPacote', 'LancarAtendimento', 'VerFaturamento'] as const).some((p) => sessao.pode(p));
  #chave = (convenio: Id | null, dia?: Dia): string => (convenio ? `${convenio}|${dia ?? ''}` : '');
  de(convenio: Id | null, dia?: Dia): Precos | null {
    return this.#m.get(this.#chave(convenio, dia)) ?? null;
  }
  /** O preço muda pouco, mas muda: lê de novo depois de um minuto, e o de antes fica na tela enquanto isso. */
  async busca(convenio: Id | null, dia?: Dia): Promise<void> {
    const k = this.#chave(convenio, dia);
    if (!this.ve() || Date.now() - (this.#quando.get(k) ?? 0) < VALE) return;
    this.#quando.set(k, Date.now());
    try {
      this.#m.set(k, await le<Precos>(`/agenda/precos${convenio ? `?convenio_id=${convenio}${dia ? `&dia=${dia}` : ''}` : ''}`));
    } catch {
      // Sem preço também se marca.
      this.#quando.delete(k);
    }
  }
  esquece(): void {
    this.#quando.clear();
  }
}
export const quanto = new Quanto();
