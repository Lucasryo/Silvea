import { sessao } from '../nucleo/sessao.svelte';
import { diaFalado, partes } from '../nucleo/tempo';
import { lista } from '../nucleo/texto';
import type { Alergia, Perguntada } from '../nucleo/tipos';

/** "Perguntado hoje por Marina": a resposta com quem ouviu e quando, para a próxima pessoa saber se pergunta de novo. */
export const naoTem = (p: Perguntada): string => `Perguntado ${diaFalado(partes(p.em, sessao.fuso).dia, sessao.hoje)} por ${p.por}`;
/** Ficha sem alergia quer dizer duas coisas: a pessoa negou, ou ninguém perguntou. Nunca se diz uma pela outra. `fora`: alguém contou ou escreveu uma que ainda não está na ficha. */
export const semAlergia = (p: Perguntada | null | undefined, fora = false): string => (fora ? 'Alergia ainda fora da ficha' : p ? 'Nega alergia' : 'Ninguém perguntou de alergia');
/** Alergia protege a pessoa em qualquer cadeira: registra quem atende, em toda profissão, e a enfermagem. */
export const registraAlergia = (): boolean => sessao.pode('EditarProntuario') || sessao.pode('ChecarInfusao');
/** Enfermagem e auxiliar: registram sinais, peso e triagem, e não escrevem no prontuário. */
export const soCuida = (): boolean => sessao.pode('ChecarInfusao') && sessao.pode('VerProntuario') && !sessao.pode('EditarProntuario');
/** O nome que a receita não consegue comparar. Com outras alergias na ficha, diz de qual fala. */
export const NAO_CONHECO = 'Não conheço esta alergia: confira você';
export function naoConheco(l: Alergia[]): string {
  const x = l.filter((a) => a.conhecida === false).map((a) => a.substancia.toLowerCase());
  return !x.length ? '' : l.length === 1 ? NAO_CONHECO : `Não conheço a alergia a ${lista(x)}: confira você`;
}
