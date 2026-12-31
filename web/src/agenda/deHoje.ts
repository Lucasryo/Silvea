import type { Compromisso, Id } from '../nucleo/tipos';

/** De quem está na sala a quem ainda vem. Quem cancelou ou faltou não entra. */
const ORDEM = ['atendimento', 'chegou', 'finalizado', 'confirmado', 'marcado'];

/** As pessoas do dia, para escolher sem digitar: quem está com você primeiro, e cada uma uma vez só. Quem não atende vê as de todos. */
export function pessoasDoDia<T extends Pick<Compromisso, 'situacao' | 'inicio' | 'profissional_id'> & { paciente: { id: Id } }>(dia: T[], meu: Id | null | undefined, limite: number): T[] {
  return dia
    .filter((c) => (!meu || c.profissional_id === meu) && ORDEM.includes(c.situacao))
    .sort((a, b) => ORDEM.indexOf(a.situacao) - ORDEM.indexOf(b.situacao) || (a.inicio < b.inicio ? -1 : 1))
    .filter((c, i, l) => l.findIndex((x) => x.paciente.id === c.paciente.id) === i)
    .slice(0, limite);
}
