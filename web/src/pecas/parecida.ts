import type { PacienteCurto } from '../nucleo/tipos';

/** Uma ficha que pode ser da mesma pessoa, e o que as duas têm igual além do nome. */
export interface Parecida extends PacienteCurto { por: ('cpf' | 'telefone' | 'nascimento')[] }
const DIZ = { cpf: 'CPF', telefone: 'telefone', nascimento: 'nascimento' };
/** "Mesmo telefone e nascimento". */
export function mesmo(por: Parecida['por']): string {
  const l = por.map((x) => DIZ[x]);
  return l.length ? `Mesmo ${l.length > 1 ? `${l.slice(0, -1).join(', ')} e ${l.at(-1)}` : l[0]}` : '';
}
