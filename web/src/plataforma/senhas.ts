import { plural } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';

/** O mesmo acesso em mais de um computador ao mesmo tempo, em pelo menos três dos últimos 30 dias. Só a conta: nunca diz de quem. */
export interface SenhaDividida { id: Id; nome: string; acessos: number; dias: number; maior: number }
export function dizSenha(s: Pick<SenhaDividida, 'acessos' | 'dias' | 'maior'>): string {
  const quando = `ao mesmo tempo em ${s.dias} dos últimos 30 dias`;
  if (s.acessos === 1) return `O mesmo acesso apareceu em ${s.maior > 2 ? 'até ' : ''}${s.maior} computadores ${quando}.`;
  return `${plural(s.acessos, 'acesso apareceu', 'acessos apareceram')} em mais de um computador ${quando}${s.maior > 2 ? `, um deles em até ${s.maior}` : ''}.`;
}
