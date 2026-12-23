import { le, pede } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { AreaId, Areas } from './tipos';

export { ehDaMinha, ordemDe } from './quem';

/** As áreas da clínica. Só quem precisa busca, e uma vez por sessão. */
class Casa {
  v = $state.raw<Areas | null>(null);
  #indo: Promise<Areas> | null = null;
  busca(denovo = false): Promise<Areas> {
    if (this.v && !denovo) return Promise.resolve(this.v);
    return (this.#indo ??= le<Areas>('/areas').then((r) => (this.v = r)).finally(() => (this.#indo = null)));
  }
  async guarda(areas: AreaId[]): Promise<Areas & { ligou: string[]; fora: string[] }> {
    const r = await pede<Areas & { ligou: string[]; fora: string[] }>('PUT', '/areas', { areas, versao: this.v?.versao });
    this.v = r;
    // O módulo que ligou muda a palavra, o menu e as telas: a sessão lê de novo.
    await sessao.abre();
    return r;
  }
}
export const casa = new Casa();
