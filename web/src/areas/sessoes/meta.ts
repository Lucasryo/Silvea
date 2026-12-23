import type { Id, Instante } from '../../nucleo/tipos';

export type Valor = number | string;
export interface PassoDaMeta { id: Id; quando: Instante; valor: number; agora: string | null; nota: string | null; por: string; atendimento_id: Id | null }
export interface Meta { id: Id; tratamento_id: Id; nome: string; comeco: Valor | null; alvo: Valor; agora: Valor | null; unidade: string | null; situacao: 'andando' | 'alcancada' | 'deixada'; chegou: boolean; passos: PassoDaMeta[]; versao: number }

/** Quanto do caminho já foi, de 0 a 1. Serve para subir (ângulo) e para descer (dor). */
export function caminho(m: Meta): number {
  if (m.situacao === 'alcancada') return 1;
  if (typeof m.alvo === 'string') return Math.min(1, Math.max(0, (m.passos.at(-1)?.valor ?? 0) / 10));
  const de = typeof m.comeco === 'number' ? m.comeco : m.passos[0]?.valor;
  const agora = typeof m.agora === 'number' ? m.agora : m.passos.at(-1)?.valor;
  if (de === undefined || agora === undefined || de === m.alvo) return m.chegou ? 1 : 0;
  return Math.min(1, Math.max(0, (agora - de) / (m.alvo - de)));
}
/** O que a pessoa digitou: número com vírgula vira número, o resto fica texto. */
export function leValor(t: string): Valor | null {
  const l = t.trim();
  if (!l) return null;
  const n = Number(l.replace(',', '.'));
  return Number.isFinite(n) ? n : l;
}
