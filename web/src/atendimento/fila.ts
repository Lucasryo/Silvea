import type { Compromisso, Id, Instante } from '../nucleo/tipos';

/**
 * Quem vem depois desta consulta: quem chegou primeiro. Sem ninguém esperando, o próximo horário de hoje, porque quem
 * trabalha sem recepção não marca chegada e ficava sem saber de quem é a vez. Conta a partir do horário desta consulta, e
 * não do relógio: quem está atrasado uma hora continua com o seguinte da lista.
 */
export function proximoDe(hoje: Compromisso[], prof: Id, agora: Instante, desta: Id | null): Compromisso | undefined {
  const meus = hoje.filter((c) => c.profissional_id === prof && c.id !== desta);
  const vez = (c: Compromisso): string => c.chegou_em ?? c.inicio;
  const chegou = meus.filter((c) => c.situacao === 'chegou').sort((a, b) => (vez(a) < vez(b) ? -1 : 1))[0];
  const inicio = hoje.find((c) => c.id === desta)?.inicio;
  const adiante = (c: Compromisso): boolean => (inicio ? c.inicio >= inicio : Date.parse(c.fim) > Date.parse(agora));
  return chegou ?? meus.filter((c) => (c.situacao === 'marcado' || c.situacao === 'confirmado') && adiante(c)).sort((a, b) => (a.inicio < b.inicio ? -1 : 1))[0];
}
