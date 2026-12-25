import { SvelteMap } from 'svelte/reactivity';
import type { Id } from '../nucleo/tipos';

/** O que a agenda diz a mais ao lado do nome. Fica vazio, e não pede nada, em clínica que só atende gente em consulta. */
export const legenda = {
  /** Por animal: "cão, de Osmar Lima". */
  dono: new SvelteMap<Id, string>(),
  /** Por horário: a sessão que ele é. */
  sessao: new SvelteMap<Id, { n: number; total: number; /** Vazio para quem não lê prontuário. */ nome: string | null }>(),
};
export const contada = (compromisso: Id): string => {
  const s = legenda.sessao.get(compromisso);
  return s ? `${s.n} de ${s.total}` : '';
};
