import { foraDoExpediente } from '../agenda/grade';
import { diaDaSemana, hora, SEMANA } from '../nucleo/tempo';
import type { Profissional } from '../nucleo/tipos';
import type { Hora } from './caso.svelte';

/**
 * A hora dita não está entre as livres. Fora do expediente, ou já passada, ainda se marca: o botão é que diz que é mesmo
 * assim. Vazio é hora ocupada ou fechada na agenda: essa a pessoa troca, ou marca como encaixe.
 */
export function porQueNao(h: Hora, dura: number, expediente: Profissional['expediente'] | undefined, hoje: string, agora: number): string {
  if (h.dia < hoje || (h.dia === hoje && h.min < agora)) return `${hora(h.min)} já passou.`;
  if (!expediente) return '';
  const s = diaDaSemana(h.dia);
  const abertas = expediente.filter((e) => e.dia === s).map((e) => ({ de: e.de_min, ate: e.ate_min }));
  const fora = foraDoExpediente(abertas, { de: h.min, ate: h.min + dura }, `${s === 0 || s === 6 ? 'no' : 'na'} ${SEMANA[s]}`);
  return fora && `Fora do expediente. ${fora}`;
}
