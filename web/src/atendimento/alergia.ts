import { sessao } from '../nucleo/sessao.svelte';
import { diaCheio, diaFalado, partes } from '../nucleo/tempo';
import { lista, semAcento } from '../nucleo/texto';
import type { Alergia, AlergiaEscrita, Negada, Perguntada } from '../nucleo/tipos';

/** "Perguntado hoje por Marina": a resposta com quem ouviu e quando, para a próxima pessoa saber se pergunta de novo. */
export const naoTem = (p: Perguntada): string => `Perguntado ${diaFalado(partes(p.em, sessao.fuso).dia, sessao.hoje)} por ${p.por}`;
/** Onde está escrito: o dia, ou o sistema antigo quando ele não disse. */
export const noDia = (em: string | null | undefined): string => (em ? `Em ${diaCheio(em)}` : 'No que veio de outro sistema');
/** As escritas em outro texto que a tela ainda não mostra por outro caminho. */
export const semRepetir = (l: AlergiaEscrita[] | undefined, ja: string[]): AlergiaEscrita[] => (l ?? []).filter((x) => !ja.some((s) => semAcento(s) === semAcento(x.substancia)));
/** O resumo de uma linha: onde está e que falta conferir. */
export const estaEscrita = (x: AlergiaEscrita): string => (x.vezes[0]?.frase ? `${noDia(x.vezes[0].em)} está escrito alergia a ${x.substancia.toLowerCase()}` : `Outro registro daqui diz alergia a ${x.substancia.toLowerCase()}`);
/** Ficha sem alergia quer dizer duas coisas: a pessoa negou, ou ninguém perguntou. Nunca se diz uma pela outra. `fora`: alguém contou ou escreveu uma que ainda não está na ficha. `negada`: um texto de antes diz que não há, e ninguém guardou. */
export const semAlergia = (p: Perguntada | null | undefined, fora = false, negada?: Negada | null): string => (fora ? 'Alergia ainda fora da ficha' : p ? 'Nega alergia' : negada ? `${noDia(negada.em)} está escrito que nega alergia` : 'Ninguém perguntou de alergia');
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
