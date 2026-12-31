import { SvelteMap } from 'svelte/reactivity';
import type { Id } from '../nucleo/tipos';

/** O que a agenda diz a mais ao lado do nome. Fica vazio, e não pede nada, em clínica que só atende gente em consulta. */
export const legenda = {
  /** Por animal: "cão, de Osmar Lima". */
  dono: new SvelteMap<Id, string>(),
  /** Por horário: a sessão que ele é. */
  sessao: new SvelteMap<Id, { n: number; total: number; /** Vazio para quem não lê prontuário. */ nome: string | null }>(),
  /** Os horários abertos fora da grade e do dia de hoje: a semana deles também está à vista. */
  abertos: new SvelteMap<object, Id>(),
};
/** Quem mostra um horário de qualquer semana avisa enquanto ele estiver na tela. Vai dentro de um `$effect`. */
export function abre(compromisso: Id | undefined): (() => void) | undefined {
  if (!compromisso) return;
  const eu = {};
  legenda.abertos.set(eu, compromisso);
  return () => void legenda.abertos.delete(eu);
}
export const contada = (compromisso: Id): string => {
  const s = legenda.sessao.get(compromisso);
  return s ? `${s.n} de ${s.total}` : '';
};
