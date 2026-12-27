import type { AjudaIa, Atendimento } from '../nucleo/tipos';

export type Ajuda = Pick<Atendimento, 'ajuda_ia' | 'ajuda_ia_contada_em'>;

const linhas = (n: number): string => (n === 1 ? '1 linha' : `${n} linhas`);
const DE: Record<AjudaIa['de'], string> = { notas: 'das anotações', conversa: 'da conversa ouvida' };

/** Uma ajuda por vez, como ela é: "2 linhas, a partir das anotações". */
export const dizUso = (u: AjudaIa): string => `${linhas(u.linhas)}, a partir ${DE[u.de] ?? DE.notas}`;
/** Para quem escreve, em poucas palavras. */
export const dizCurto = (l: AjudaIa[]): string => `A IA ajudou em ${linhas(l.reduce((n, u) => n + u.linhas, 0))}`;
/** Para quem lê depois, inteiro. `quem` é quem atendeu, e `dono`, quem soube: o paciente ou o tutor. */
export function dizAjuda(a: Ajuda, quem: string, dono: string): string {
  if (!a.ajuda_ia.length) return '';
  const de = [...new Set(a.ajuda_ia.map((u) => DE[u.de] ?? DE.notas))].join(' e ');
  const n = a.ajuda_ia.reduce((t, u) => t + u.linhas, 0);
  return `Uma inteligência artificial organizou ${linhas(n)} deste texto, a partir ${de}. ${quem} conferiu.${a.ajuda_ia_contada_em ? ` O ${dono} soube.` : ''}`;
}
