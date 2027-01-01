import type { Centavos, Dia, Id } from '../nucleo/tipos';
import { diaCurto } from '../nucleo/tempo';
import { plural } from '../nucleo/texto';

/** O que falta lançar no Receita Saúde, o recibo eletrônico da Receita de quem recebe no CPF. A Silvea não lança lá. */
export type Falta = 'cpf_de_quem_pagou' | 'cpf_do_paciente' | 'quem_atendeu';
export interface Lancar {
  lancamento_id: Id;
  profissional_id: Id | null;
  profissional: string | null;
  dia: Dia;
  paciente_id: Id;
  paciente: string;
  paciente_cpf: string | null;
  pagador: string;
  pagador_cpf: string | null;
  outro_paga: boolean;
  o_que: string;
  valor: Centavos;
  marca_id: Id | null;
  lancado: Centavos | null;
  lancado_em: Dia | null;
  /** `mudou`: lançado com um valor, e depois voltou dinheiro. */
  situacao: 'falta' | 'lancado' | 'mudou';
  falta: Falta[];
  ate: Dia;
}
export interface Saude { usa: boolean; de: Dia; ate: Dia; itens: Lancar[] }
export interface AvisoSaude { usa: boolean; falta: number; valor: Centavos; mudou: number; ate: Dia | null; do_ano_passado: number }

export const chave = (x: Lancar): string => `${x.lancamento_id}${x.profissional_id ?? ''}`;
/** A frase do botão. Sem nada a fazer, nulo: a tela não diz nada. */
export function avisa(a: AvisoSaude | null): { t: string; diz: string } | null {
  if (!a?.usa || (!a.falta && !a.mudou)) return null;
  if (!a.falta) return { t: `${plural(a.mudou, 'lançamento mudou', 'lançamentos mudaram')} depois do Receita Saúde`, diz: 'Voltou dinheiro: cancele lá e lance o valor certo' };
  const prazo = a.ate ? ` até ${diaCurto(a.ate)}` : '';
  return { t: `Falta lançar ${a.falta} no Receita Saúde`, diz: a.do_ano_passado ? `${a.do_ano_passado === a.falta ? 'Do ano passado' : `${a.do_ano_passado} do ano passado`},${prazo}` : 'A Silvea não lança na Receita. Você lança lá e marca aqui' };
}
/** O que foi devolvido inteiro não se lança de novo: só se cancela lá e se tira a marca aqui. */
export const seMarca = (x: Lancar): boolean => x.situacao !== 'lancado' && x.valor > 0;
export const oQueMudou = (x: Lancar): string => (x.valor ? 'O valor mudou depois de lançado. Cancele lá, lance este e marque de novo' : 'O dinheiro voltou inteiro. Cancele lá e tire a marca');
/** O primeiro dia que ainda se lança, do jeito que o servidor conta: o ano passado só até fevereiro. */
export const comeco = (hoje: Dia): Dia => `${Math.max(2025, Number(hoje.slice(0, 4)) - (Number(hoje.slice(5, 7)) <= 2 ? 1 : 0))}-01-01`;
