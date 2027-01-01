import { semAcento } from '../nucleo/texto';
import type { ServicoDele } from './tipos';

/** Nomes que a clínica reconhece de longe, para tocar em vez de escrever. Não é a lista de quem existe: o campo ao lado aceita qualquer um. */
export const CONHECIDOS = ['Unimed', 'Bradesco Saúde', 'SulAmérica', 'Amil', 'Hapvida', 'NotreDame Intermédica', 'Porto Saúde', 'Cassi', 'Geap', 'Saúde Caixa', 'Postal Saúde', 'Saúde Petrobras', 'Omint', 'Care Plus', 'Golden Cross', 'Prevent Senior'];

/** O serviço de que se fala quando se diz "a consulta": o que se chama assim, e não o retorno. Sem nenhum, o primeiro. */
export function aConsulta<T extends Pick<ServicoDele, 'nome'>>(l: T[]): T | null {
  const n = (x: T): string => semAcento(x.nome).trim();
  return l.find((x) => n(x) === 'consulta') ?? l.find((x) => n(x).startsWith('consulta') && !n(x).includes('retorno')) ?? l.find((x) => !n(x).includes('retorno')) ?? l[0] ?? null;
}
/** Dias do contrato: de 1 a 730, ou nada. `undefined` é que não dá para ler. */
export function leDias(t: string): number | null | undefined {
  if (!t.trim()) return null;
  const n = /^\d{1,3}$/.test(t.trim()) ? Number(t) : 0;
  return n >= 1 && n <= 730 ? n : undefined;
}
