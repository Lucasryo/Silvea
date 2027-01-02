import type { Id } from '../nucleo/tipos';
import type { Chegada } from './chegada.svelte';

/** O que se usa no primeiro dia de uma clínica médica. O resto continua na busca e no endereço, e volta ao menu sozinho. */
const USA = new Set(['hoje', 'agenda', 'atendimento', 'pacientes', 'receita', 'documentos', 'caixa', 'servicos', 'configuracoes']);
/** Até a primeira consulta de verdade, e no máximo na primeira semana. */
export const noPrimeiroDia = (c: Chegada | null): boolean => Boolean(c?.respondido && c.dia !== null && c.dia < 7 && c.fatos?.encerradas === 0);
/** Quem só atende particular não vê convênio no menu, hoje nem depois, até cadastrar um. */
export const semConvenio = <T extends { raiz: string }>(telas: T[], recebe: Chegada['recebe'], tem: boolean, aberta: string | undefined): T[] =>
  recebe === 'particular' && !tem ? telas.filter((t) => t.raiz !== 'convenios' || t.raiz === aberta) : telas;
/** A mesma regra na ficha de uma pessoa: sem convênio na clínica, só se fala dele se ela tiver um. */
export const falaDeConvenio = (recebe: Chegada['recebe'], tem: boolean, dela: string | null | undefined): boolean => recebe !== 'particular' || tem || Boolean(dela);
/** Quem só atende por convênio, e por um só, já tem a resposta: a ficha nova nasce com ele, e trocar é um toque. */
export const convenioDeSempre = (recebe: Chegada['recebe'], itens: { id: Id }[] | null | undefined): Id | null => (recebe === 'convenio' && itens?.length === 1 ? itens[0]!.id : null);
/** `aberta` nunca some do menu enquanto a pessoa está nela. */
export function soOQueUsa<T extends { raiz: string }>(telas: T[], recebe: Chegada['recebe'], aberta: string | undefined): T[] {
  return telas.filter((t) => USA.has(t.raiz) || t.raiz === aberta || (t.raiz === 'convenios' && recebe !== 'particular'));
}
