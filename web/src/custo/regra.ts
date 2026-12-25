/** Quanto custa abrir a porta. As mesmas três contas servem à tela, à simulação e à lista de serviços, em centavos inteiros. */
import type { Centavos, Id } from '../nucleo/tipos';

export type Onde = 'casa' | 'atendimento' | 'fora';
export interface Parte { categoria: string; onde: Onde; media: Centavos; dito: Centavos | null; versao: number; de_fabrica: Onde }
export interface Servico { id: Id; nome: string; preco: Centavos | null; minutos: number }
export interface Custo { meses: string[]; partes: Parte[]; entrou: Centavos; taxas: Centavos; atendimentos: number; atendidos_min: number; abertos_min: number; dias: number; servicos: Servico[] }

/** O que a pessoa experimenta: mais ou menos gasto por mês, mais ou menos atendimentos, preço médio em porcentagem. */
export interface Ensaio { gasto: Centavos; atende: number; preco: number }
export const NADA: Ensaio = { gasto: 0, atende: 0, preco: 0 };

export const valeDe = (p: Parte): Centavos => p.dito ?? p.media;
export const soma = (c: Custo, onde: Onde): Centavos => c.partes.reduce((t, p) => t + (p.onde === onde ? valeDe(p) : 0), 0);

export interface Conta {
  /** Tudo o que se paga por mês com ou sem paciente. */
  casa: Centavos;
  /** De cada dez mil que entram, quanto vai embora em taxa, material, repasse e imposto. */
  vai: number;
  atendimentos: number;
  minutos: number;
  /** A hora atendida paga a casa inteira, também a hora vazia. */
  hora: Centavos | null;
  horaAberta: Centavos | null;
  /** O que um atendimento traz, em média, e o que deixa para a casa. */
  traz: Centavos | null;
  deixa: Centavos | null;
  /** Quantos atendimentos pagam o mês. Nulo quando nenhum número paga. */
  precisa: number | null;
  sobra: Centavos;
}

const divide = (a: number, b: number): number | null => (b > 0 ? Math.round(a / b) : null);

export function conta(c: Custo, e: Ensaio = NADA): Conta {
  const casa = Math.max(0, soma(c, 'casa') + e.gasto);
  const cada = soma(c, 'atendimento') + c.taxas;
  const vai = c.entrou > 0 ? Math.min(10_000, Math.round((cada * 10_000) / c.entrou)) : 0;
  const atendimentos = Math.max(0, c.atendimentos + e.atende);
  const minutos = c.atendimentos ? Math.round((c.atendidos_min * atendimentos) / c.atendimentos) : 0;
  const traz = c.atendimentos && c.entrou > 0 ? Math.round((c.entrou * (100 + e.preco)) / 100 / c.atendimentos) : null;
  // Imposto, taxa e repasse acompanham o preço. O material fica junto: é a parte pequena, e a conta erra para o lado seguro.
  const deixa = traz === null ? null : Math.round((traz * (10_000 - vai)) / 10_000);
  return {
    casa, vai, atendimentos, minutos, traz, deixa,
    hora: divide(casa * 60, minutos),
    horaAberta: divide(casa * 60, c.abertos_min),
    precisa: deixa && deixa > 0 ? Math.ceil(casa / deixa) : null,
    sobra: (deixa ?? 0) * atendimentos - casa,
  };
}

/** O preço que empata: paga o tempo de sala e o que vai embora com ele. Sobe até o real seguinte. */
export function piso(k: Conta, minutos: number): Centavos | null {
  if (!k.casa || !k.minutos || k.vai >= 10_000) return null;
  const tempo = (k.casa * minutos) / k.minutos;
  return Math.ceil((tempo * 10_000) / (10_000 - k.vai) / 100) * 100;
}
/** O que fica de um preço, pago o tempo da sala. Negativo é quanto se perde a cada vez. */
export function fica(k: Conta, preco: Centavos, minutos: number): Centavos | null {
  if (!k.minutos) return null;
  return Math.round((preco * (10_000 - k.vai)) / 10_000 - (k.casa * minutos) / k.minutos);
}
/** Quantos dias de trabalho do mês vão embora pagando a casa. Nulo quando o mês inteiro não paga. */
export function diasQuePagam(k: Conta, dias: number): number | null {
  if (k.precisa === null || !k.atendimentos || !dias || k.precisa > k.atendimentos) return null;
  return Math.min(dias, Math.ceil((k.precisa * dias) / k.atendimentos));
}
/** Falta algo para a conta ser de verdade: o que perguntar primeiro. */
export const semResposta = (c: Custo): Parte[] => c.partes.filter((p) => p.onde === 'casa' && !valeDe(p));
