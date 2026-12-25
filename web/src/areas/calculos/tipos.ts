import type { Dia } from '../../nucleo/tipos';

/** O contrato é docs/API-AREAS.md, em Contas da consulta. */
export interface CampoDaConta { id: string; nome: string; tipo: 'numero' | 'dia' | 'sexo' | 'base'; unidade: string | null; min: number | null; max: number | null; casas: number; ficha: string | null }
export type ValorDaConta = number | string | null;
export interface Usou extends CampoDaConta { valor: number | string; texto: string; de: 'cadastro' | 'ficha' | 'exame' | 'agora'; em: Dia | null; velho: string | null }
export interface Falta extends CampoDaConta { porque: string | null; opcional: boolean }
export interface Fonte { texto: string; url: string }
export interface Faixa { nome: string; curto: string; diz: string; de: number; ate: number }
export interface Regua { itens: Faixa[]; em: number | null; fonte: Fonte }
export interface Ponto { em: Dia; v: number }
export interface Calculo {
  id: string;
  nome: string;
  metodo: string;
  resultado: { valor: number; texto: string; unidade: string } | null;
  mais: { nome: string; texto: string }[];
  usou: Usou[];
  falta: Falta[];
  nao_vale: string | null;
  avisos: string[];
  regua: Regua | null;
  formula: string;
  fonte: Fonte;
  ressalva: string;
  frase: string | null;
  no_tempo: Ponto[];
}
export interface Resposta { contas: Calculo[]; fora: Record<string, string> }
