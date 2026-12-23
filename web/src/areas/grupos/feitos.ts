import type { Id } from '../../nucleo/tipos';
import type { Feito } from './tipos';
/** Os rascunhos que acabaram de nascer: quem abre um para conferir e volta encontra a lista, com os avisos de alergia, no lugar. */
export const ultimos: { grupo: Id; feitos: Feito[]; pediu: Record<Id, number | null> } = { grupo: '', feitos: [], pediu: {} };
