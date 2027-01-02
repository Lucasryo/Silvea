import type { Id, Instante } from '../nucleo/tipos';
import { plural } from '../nucleo/texto';

/** O que falta para o dia estar fechado, contado no servidor: a mesma conta do Hoje. */
export interface Solto { id: Id; paciente: string; profissional: string; situacao: string; inicio: Instante }
export interface Aberta { id: Id; compromisso_id: Id | null; paciente: string; profissional: string; profissional_id: Id; usuario_id: Id | null; comecou_em: Instante; dia: string | null }
export interface SemCobranca { compromisso_id: Id | null; paciente_id: Id; paciente: string; tipo: string; quando: Instante }
export interface Fim { soltos: Solto[]; abertas: Aberta[]; /** Nulo é para quem não recebe. */ sem_cobranca: SemCobranca[] | null }

/** Atendido sem nada cobrado e que ainda não está na lista de quem saiu sem pagar: a mesma pessoa não aparece duas vezes. */
export const semConta = (f: Fim | null, saiu: { id: Id; conta: { paciente: { id: Id } } }[]): SemCobranca[] =>
  (f?.sem_cobranca ?? []).filter((x) => !saiu.some((s) => s.id === x.compromisso_id || s.conta.paciente.id === x.paciente_id));

/** As abertas por quem abriu: as de quem olha vêm soltas, e as dos outros viram um pedido só para cada um. */
export function porQuem(v: Aberta[], eu: Id | null | undefined): { minhas: Aberta[]; outros: { id: Id; nome: string; usuario: Id | null; v: Aberta[] }[] } {
  const outros = new Map<Id, { id: Id; nome: string; usuario: Id | null; v: Aberta[] }>();
  for (const a of v) {
    if (a.profissional_id === eu) continue;
    const g = outros.get(a.profissional_id) ?? { id: a.profissional_id, nome: a.profissional, usuario: a.usuario_id, v: [] };
    g.v.push(a);
    outros.set(a.profissional_id, g);
  }
  return { minhas: v.filter((a) => a.profissional_id === eu), outros: [...outros.values()] };
}

/** O que falta, numa frase. Vazio só quando as três contas deram zero. */
export function falta(f: Fim): string {
  const v = [
    f.soltos.length && plural(f.soltos.length, 'horário sem desfecho', 'horários sem desfecho'),
    f.abertas.length && plural(f.abertas.length, 'consulta aberta', 'consultas abertas'),
    f.sem_cobranca?.length && plural(f.sem_cobranca.length, 'atendimento sem cobrança', 'atendimentos sem cobrança'),
  ].filter(Boolean) as string[];
  return v.length > 1 ? `${v.slice(0, -1).join(', ')} e ${v.at(-1)!}` : (v[0] ?? '');
}

/** "Fechar o dia", "posso fechar o caixa hoje?", "falta algo para fechar o dia?". Dia dito, como em "fechar o dia 12", é outra coisa: bloqueia a agenda. */
export const pedeFim = (t: string): boolean =>
  /\b(?:fech\w+|encerr\w+|termin\w+)\s+(?:(?:o|meu|nosso)\s+)*(?:dia|caixa|expediente)(?:\s+(?:de\s+)?hoje)?(?:\s+(?:por favor|agora))?\s*[?.!]*$/i.test(t.trim());
