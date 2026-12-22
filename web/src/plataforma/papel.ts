import type { Id } from '../nucleo/tipos';

/** Os papéis da equipe. Todos veem tudo, porque aqui não há dado de paciente; mudar depende do papel, e o servidor confere de novo. */
export type Papel = 'dono' | 'operacao' | 'atendimento' | 'financeiro' | 'leitura';
export const PAPEIS: Record<Papel, { t: string; faz: string }> = {
  dono: { t: 'Dono', faz: 'Muda tudo. Só ele põe gente e cria chave.' },
  operacao: { t: 'Operação', faz: 'Recursos, erros, alertas e canais.' },
  atendimento: { t: 'Atendimento', faz: 'Clínicas, recados e o que cada uma ganha à parte.' },
  financeiro: { t: 'Financeiro', faz: 'Planos, mensalidades e contrato.' },
  leitura: { t: 'Leitura', faz: 'Vê tudo e não muda nada.' },
};
export type Area = 'equipe' | 'operacao' | 'clientes' | 'cobranca';
const PODE: Record<Papel, Area[]> = { dono: ['equipe', 'operacao', 'clientes', 'cobranca'], operacao: ['operacao'], atendimento: ['clientes'], financeiro: ['cobranca'], leitura: [] };
export interface Eu { id: Id; nome: string; email: string; papel: Papel }
export const pode = (eu: Pick<Eu, 'papel'>, a: Area): boolean => PODE[eu.papel].includes(a);
