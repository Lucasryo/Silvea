import { semAcento } from '../nucleo/texto';
import type { Centavos, Id } from '../nucleo/tipos';

/** O serviço que se cobra à parte, como o servidor conta. Quem só atende não recebe preço. */
export interface Servico { id: Id; nome: string; preco: Centavos | null; /** Também tem hora marcada: não é o que se procura primeiro. */ na_agenda: boolean }
export interface Feito { id: Id; nome: string; valor: Centavos | null; convenio: boolean; pago: boolean; lancamento_id?: Id | null }
export interface AParte { convenio: { id: Id; nome: string } | null; /** Só pela ficha: no horário, quem fez é quem atendeu. */ quem: { id: Id; nome: string }[] | null; servicos: Servico[]; feitos: Feito[] }

/** Quantos cabem à mão, sem procurar. */
export const A_MAO = 6;
/** O que aparece para tocar. Sem busca, só os cobrados à parte. Com busca, a tabela inteira, e o que começa igual vem antes. */
export function mostra(l: Servico[], busca: string): Servico[] {
  const b = semAcento(busca.trim());
  if (!b) return l.filter((s) => !s.na_agenda).slice(0, A_MAO);
  const peso = (s: Servico): number => (semAcento(s.nome).startsWith(b) ? 0 : 2) + (s.na_agenda ? 1 : 0);
  return l.filter((s) => semAcento(s.nome).includes(b)).sort((x, y) => peso(x) - peso(y)).slice(0, A_MAO);
}
/** O campo de procurar só existe quando esconde alguma coisa. */
export const procura = (l: Servico[]): boolean => l.length > mostra(l, '').length;

export interface Escolha { servico: Servico; quem?: Id | undefined; convenio?: boolean | undefined }
/** O que ainda falta perguntar antes de anotar, uma coisa por vez. */
export function falta(d: AParte, e: Escolha): 'quem' | 'convenio' | null {
  if (d.quem && !e.quem && d.quem.length !== 1) return 'quem';
  return d.convenio && e.convenio === undefined ? 'convenio' : null;
}
export function corpo(d: AParte, e: Escolha): { procedimento_id: Id; profissional_id?: Id; convenio?: boolean } {
  const quem = e.quem ?? d.quem?.[0]?.id;
  return { procedimento_id: e.servico.id, ...(quem && { profissional_id: quem }), ...(e.convenio !== undefined && { convenio: e.convenio }) };
}
