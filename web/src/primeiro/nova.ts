import { sessao } from '../nucleo/sessao.svelte';
import { comeco } from './chegada.svelte';

/** O que este aparelho já mostrou sozinho uma vez. Não diz se a clínica começou. */
export const CHAVE = 'silvea.comecou';
/** A clínica que ainda não marcou nem atendeu ninguém vê a prévia das telas do dia. Quem diz é o servidor, pelo que
 *  aconteceu nela: vale igual em todo aparelho, e dito que começou não se pergunta mais. */
export async function clinicaNova(): Promise<boolean> {
  if (!sessao.pode('VerAgenda')) return false;
  const id = sessao.clinica!.id;
  if (!comeco.andou(id)) await comeco.olha(id);
  return comeco.comecou === false;
}
