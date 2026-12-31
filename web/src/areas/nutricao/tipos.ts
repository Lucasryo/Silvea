import type { Dia, Id } from '../../nucleo/tipos';

/** Nutriente que a fonte não mediu vem ausente, nunca zero. */
export type Nutrientes = Partial<Record<string, number>>;
export interface Medida { nome: string; gramas: number }
export interface Alimento { id: Id; nome: string; grupo: string; fonte: string; por_100g: Nutrientes; medidas: Medida[]; proprio: boolean; receita?: { minutos: number | null; alergenos: string[] } }
export interface Porcao { alimento_id: Id; nome: string; gramas: number; medida: string | null; quantidade: number | null }
export interface Item extends Porcao { id: Id; trocas: Porcao[] }
export interface Refeicao { id: Id; nome: string; hora: string | null; itens: Item[]; nota: string | null }
export interface Meta { kcal: number | null; proteina: number | null; carbo: number | null; gordura: number | null }
export interface PlanoCurto { id: Id; nome: string; situacao: 'rascunho' | 'valendo' | 'encerrado' | 'modelo'; de: Dia | null; ate: Dia | null; kcal: number | null; por: string | null; versao: number }
export interface Plano { id: Id; paciente_id: Id | null; nome: string; situacao: PlanoCurto['situacao']; meta: Meta | null; refeicoes: Refeicao[]; orientacoes: string | null; de: Dia | null; ate: Dia | null; somas: { total: Nutrientes; refeicoes: Record<Id, Nutrientes>; sem_dado: string[] }; alimentos?: Alimento[]; avisos?: { refeicao_id: Id; item_id: Id; alimento: string; por: string; alergia: string }[]; por: string | null; versao: number }
export interface Troca { alimento: Alimento; gramas: number; medida: string | null; quantidade: number | null; diferenca: Nutrientes }
export interface Rende { porcoes: number; gramas: number | null }
export interface Cozinha { id: Id; nome: string; rende: Rende; ingredientes: Porcao[]; alimentos?: Alimento[]; preparo: string; minutos: number | null; alergenos: string[]; por_porcao: Nutrientes; sem_dado: string[]; versao: number }
export interface Compras { grupos: { nome: string; itens: Porcao[] }[] }
