import { MESES } from '../nucleo/tempo';
import type { Dia } from '../nucleo/tipos';
/** "dez de 2026". */
export const mesCurto = (d: Dia): string => `${MESES[+d.slice(5, 7) - 1]!.slice(0, 3)} de ${d.slice(0, 4)}`;
