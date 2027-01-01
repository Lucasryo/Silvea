import type { Dia, PacienteCurto } from '../nucleo/tipos';
import { diaCheio } from '../nucleo/tempo';

/** Uma ficha que pode ser da mesma pessoa, e o que as duas têm igual além do nome. Só o nome, inteiro ou quase: `nome`. */
export interface Parecida extends PacienteCurto { por: ('cpf' | 'telefone' | 'nascimento' | 'nome')[]; /** Só para quem vê a agenda. */ ultima_visita?: Dia | null }
const DIZ = { cpf: 'CPF', telefone: 'telefone', nascimento: 'nascimento' };
/** "Mesmo telefone e nascimento", ou "Só o nome é igual". */
export function mesmo(por: Parecida['por']): string {
  const l = por.flatMap((x) => (x === 'nome' ? [] : [DIZ[x]]));
  if (!l.length) return por.length ? 'Só o nome é parecido' : '';
  return `Mesmo ${l.length > 1 ? `${l.slice(0, -1).join(', ')} e ${l.at(-1)}` : l[0]}`;
}
/** O telefone só para reconhecer: o DDD e os quatro últimos. */
export function mascara(t: string): string {
  const d = t.replace(/\D/g, '').replace(/^55(?=\d{10,11}$)/, '');
  return d.length < 8 ? '' : `${d.length >= 10 ? `(${d.slice(0, 2)}) ` : ''}•••• ${d.slice(-4)}`;
}
/** O que distingue uma pessoa da outra. O que falta na ficha também se diz: é por faltar que a pergunta existe. */
export const distingue = (p: Parecida): string[] => [
  p.nascimento ? `nascimento ${diaCheio(p.nascimento)}` : 'sem nascimento na ficha',
  (p.telefone && mascara(p.telefone)) || 'sem telefone na ficha',
  ...(p.ultima_visita === undefined ? [] : [p.ultima_visita ? `última visita em ${diaCheio(p.ultima_visita)}` : 'nunca veio']),
];
