import { le } from '../../nucleo/api';
import { casa, ordemDe } from '../areas.svelte';
import type { Ficha } from '../tipos';
import { fichasDe } from './regra';

let lista: Promise<Ficha[]> | null = null;
/** As definições moram no servidor e não mudam no meio do dia. A ordem é a de quem atende: primeiro as da área dele, depois as outras da clínica. */
export const fichasDaClinica = (): Promise<Ficha[]> =>
  (lista ??= Promise.all([le<{ itens: Ficha[] }>('/fichas'), casa.busca()])
    .then(([r, a]) => fichasDe(r.itens, a.minha, ordemDe(a)))
    .catch((e: unknown) => {
      lista = null;
      throw e;
    }));
