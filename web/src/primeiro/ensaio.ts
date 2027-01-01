import type { Recebe } from './respostas';

export type Parada = 'chegar' | 'escrever' | 'papel' | 'receber';
/** O paciente do ensaio. Não existe em clínica nenhuma, e nada dele vai para o servidor. */
export const GENTE = { nome: 'Helena Prado', idade: '42 anos', hora: '10:20' };
export const BICHO = { nome: 'Paçoca', idade: '4 anos, de Helena Prado', hora: '10:20' };
export const EXEMPLO = 'Veio para a consulta de rotina e trouxe os exames que pedi. Conta que está bem. Conversamos sobre os resultados. Volta em seis meses.';
export const VALOR = 20_000;

/** O caminho de cada um: quem não abre prontuário ensaia só chegar e receber. */
export const paradas = (atende: boolean, recebe: boolean): Parada[] => ['chegar', ...(atende ? (['escrever', 'papel'] as const) : []), ...(recebe ? (['receber'] as const) : [])];
/** O que a Silvea leria nesta frase. No ensaio é uma regra só, para mostrar como é. */
export const leu = (t: string): string => {
  const m = /\b(?:volta|retorn[ao])[^.]{0,20}?\bem ((?:\w+|\d+) (?:dias?|semanas?|m[eê]s(?:es)?))/i.exec(t);
  return m ? `Marcar o retorno para daqui a ${m[1]!.toLowerCase()}` : '';
};
/** Por convênio não se cobra na hora: a consulta vai para o lote. Quem atende os dois escolhe. */
export const cobra = (r: Recebe | null, escolheu: 'particular' | 'convenio' | null): 'particular' | 'convenio' | 'pergunta' => (r === 'os_dois' ? (escolheu ?? 'pergunta') : r === 'convenio' ? 'convenio' : 'particular');
