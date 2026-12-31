import { untrack } from 'svelte';
import { le } from '../nucleo/api';
import type { Areas } from './tipos';

export { ehDaMinha, ordemDe } from './quem';

/** As áreas da clínica. Só quem precisa busca, e uma vez por sessão. Quem escolhe é o painel da Silvea. */
class Casa {
  v = $state.raw<Areas | null>(null);
  #indo: Promise<Areas> | null = null;
  busca(denovo = false): Promise<Areas> {
    // Quem busca dentro de um efeito não pode buscar tudo de novo quando a resposta chega.
    const v = untrack(() => this.v);
    if (v && !denovo) return Promise.resolve(v);
    return (this.#indo ??= le<Areas>('/areas').then((r) => (this.v = r)).finally(() => (this.#indo = null)));
  }
}
export const casa = new Casa();
