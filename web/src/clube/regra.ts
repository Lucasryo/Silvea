import { reais } from '../nucleo/dinheiro';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

export interface Nome { id: Id; nome: string }
export interface Incluido { procedimento_id: Id; nome: string; vezes: number | null; cada: 'mes' | 'ano' }
export interface Plano {
  id: Id; nome: string; texto: string | null; preco: Centavos; carencia_dias: number; dependentes: number; desconto: number; ativo: boolean; versao: number;
  inclui: Incluido[]; na_tabela: Centavos; pessoas: number; por_mes: Centavos; titulares: number;
}
export interface Adesao {
  id: Id; plano_id: Id; titular: Nome; contrato: Pick<Plano, 'nome' | 'preco' | 'carencia_dias' | 'dependentes' | 'desconto' | 'inclui'>;
  inicio: Dia; dia_vence: number; situacao: 'ativa' | 'cancelada'; cancelada_em: Instante | null; motivo: string | null;
  pessoas: (Nome & { titular: boolean })[]; atrasadas: number; proxima: Dia | null; vai_ate: Dia | null; versao: number;
}
export interface Saldo { procedimento_id: Id; vezes: number | null; cada: 'mes' | 'ano'; usadas: number; volta_em: Dia }
export interface Uso { id: Id; paciente: Nome; procedimento: Nome; dia: Dia; valor: Centavos; liberado: string | null; por: string; desfeito_em: Instante | null; versao: number }
export interface Mensalidade { numero: number; lancamento_id: Id; valor: Centavos; vence_em: Dia; situacao: 'previsto' | 'confirmado' | 'cancelado' }
export interface Inteira { adesao: Adesao; saldo: Saldo[]; usos: Uso[]; mensalidades: Mensalidade[]; libera_em: Dia; aviso: string }
export interface Conta { pago: Centavos; meses_pagos: number; deve: Centavos; sai_do_caixa: Centavos; meses_que_saem: number; usado_na_tabela: Centavos }

export const quantas = (i: Pick<Incluido, 'vezes' | 'cada'>): string => (i.vezes === null ? 'sem limite' : `${i.vezes} por ${i.cada === 'mes' ? 'mês' : 'ano'}`);
export const sobra = (s: Saldo): number | null => (s.vezes === null ? null : Math.max(0, s.vezes - s.usadas));
/** Quanto do que tem limite já foi usado neste período, de 0 a 1. A altura da água na carteirinha. */
export function nivel(saldo: Saldo[]): number {
  const v = saldo.filter((s) => s.vezes !== null);
  const total = v.reduce((t, s) => t + s.vezes!, 0);
  return total ? Math.min(1, v.reduce((t, s) => t + Math.min(s.usadas, s.vezes!), 0) / total) : 0;
}
export type Tom = 'pago' | 'vencida' | 'futura' | 'fora';
export const tomDe = (m: Mensalidade, hoje: Dia): Tom => (m.situacao === 'confirmado' ? 'pago' : m.situacao === 'cancelado' ? 'fora' : m.vence_em < hoje ? 'vencida' : 'futura');
/** O plano compensa para quem usa tudo? Menos que a tabela, a diferença. Nulo quando não dá para comparar. */
export const economia = (p: Pick<Plano, 'preco' | 'na_tabela'>): Centavos | null => (p.na_tabela > p.preco ? p.na_tabela - p.preco : null);
/** A frase do alto: o dinheiro que já está combinado antes de o mês começar. */
export function frase(planos: Plano[]): string {
  const mes = planos.reduce((t, p) => t + p.por_mes, 0);
  return mes ? `${reais(mes)} entram todo mês` : 'Ninguém em um plano ainda';
}
/** Quase no fim: hora de renovar. O servidor aceita com até dois meses pela frente. */
export function renova(a: Adesao, hoje: Dia): boolean {
  if (a.situacao !== 'ativa' || !a.vai_ate) return false;
  const [h, v] = [Date.parse(hoje), Date.parse(a.vai_ate)];
  return v - h < 60 * 864e5;
}
