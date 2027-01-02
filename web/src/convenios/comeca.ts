import { semAcento } from '../nucleo/texto';
import type { ServicoDele } from './tipos';

/** Nomes que a clínica reconhece de longe, para tocar em vez de escrever. Não é a lista de quem existe: o campo ao lado aceita qualquer um. */
export const CONHECIDOS = ['Unimed', 'Bradesco Saúde', 'SulAmérica', 'Amil', 'Hapvida', 'NotreDame Intermédica', 'Porto Saúde', 'Cassi', 'Geap', 'Saúde Caixa', 'Postal Saúde', 'Saúde Petrobras', 'Omint', 'Care Plus', 'Golden Cross', 'Prevent Senior'];

/** Os que a planilha de pacientes já cita, pelo nome de sempre. O parecido não conta: "Unimed Manaus" pode não ser a Unimed da clínica. */
export const daPlanilha = (escritos: readonly string[]): string[] => CONHECIDOS.filter((c) => escritos.some((t) => semAcento(t).trim() === semAcento(c)));

/** O convênio marcado que pode ser o deste texto: "Unimed Curitiba" e "Unimed". Com dois que servem, ninguém escolhe. */
export function maisPerto(texto: string, marcados: readonly string[]): string | null {
  const t = semAcento(texto).trim();
  const serve = marcados.filter((m) => t !== semAcento(m).trim() && t.startsWith(`${semAcento(m).trim()} `));
  return serve.length === 1 ? serve[0]! : null;
}

/** O serviço de que se fala quando se diz "a consulta": o que se chama assim, e não o retorno. Sem nenhum, o primeiro. */
export function aConsulta<T extends Pick<ServicoDele, 'nome'>>(l: T[]): T | null {
  const n = (x: T): string => semAcento(x.nome).trim();
  return l.find((x) => n(x) === 'consulta') ?? l.find((x) => n(x).startsWith('consulta') && !n(x).includes('retorno')) ?? l.find((x) => !n(x).includes('retorno')) ?? l[0] ?? null;
}
/**
 * Ninguém disse quanto este convênio paga: nem um valor, nem "o mesmo do particular", que fica guardado como preço vazio
 * com a data de quando passou a valer. Sem a resposta, a conta não usa o preço do particular por conta própria.
 */
export const semResposta = (s: Pick<ServicoDele, 'preco' | 'desde'> | null, preco: number | null, mesmo: boolean): boolean => Boolean(s) && !preco && !mesmo;
/** A clínica já respondeu que ele paga o preço da tabela dela. */
export const pagaIgual = (s: Pick<ServicoDele, 'preco' | 'desde'> | null): boolean => Boolean(s && s.preco === null && s.desde);
/** O serviço está sem valor para este convênio. Vazio com data é outra coisa: a clínica disse que ele paga o da tabela dela. */
export const faltaValor = (s: Pick<ServicoDele, 'preco' | 'desde'>): boolean => !s.preco && !pagaIgual(s);
/** O que se grava na consulta: o valor, vazio para "o mesmo do particular", e zero para "ainda não sei". */
export const paraGravar = (preco: number | null, mesmo: boolean): number | null => preco || (mesmo ? null : 0);
/** Dias do contrato: de 1 a 730, ou nada. `undefined` é que não dá para ler. */
export function leDias(t: string): number | null | undefined {
  if (!t.trim()) return null;
  const n = /^\d{1,3}$/.test(t.trim()) ? Number(t) : 0;
  return n >= 1 && n <= 730 ? n : undefined;
}
