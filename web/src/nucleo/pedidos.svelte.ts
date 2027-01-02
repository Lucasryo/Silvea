import type { Component } from 'svelte';
import type { Forma } from '../dinheiro/tipos';
import type { Origem } from '../pecas/lugar';
import type { ItemReceita } from './tipos';

/** O que uma tela pede para a outra. Passa pela memória, nunca pelo endereço: tem nome de paciente. */
export interface QuemMarcar { id: string; nome: string }
export interface ReceitaPedida { paciente: { id: string; nome: string }; atendimento_id: string | null; /** O texto da consulta: cada remédio que ele manda tomar vira um item. */ texto?: string; /** O que já está em outra receita desta consulta: não entra de novo. */ ja?: string[]; /** Itens já escolhidos no catálogo: entram como estão. */ itens?: ItemReceita[] }
/** O que o caixa já sabe quando alguém pede para lançar. */
export interface LancaPedido { tipo: 'entrada' | 'saida'; descricao: string; valor: number | null; vence: string | null; parcelas: number; /** A mesma conta todo mês, e não uma dividida. */ mensal?: boolean; forma: Forma | null; categoria?: string; paciente?: QuemMarcar | null }
/** `so` são as contas da pessoa, sem olhar o horário de hoje. `conta` é a que já vem marcada. */
export interface ReceberPedido extends QuemMarcar { so?: boolean; conta?: string; de?: Origem }
export interface FecharPedido { dia: string; quem: string; ini: number; fim: number; motivo: string }
class Pedidos {
  marcar = $state<{ paciente: QuemMarcar | null; tipo_id?: string; desde?: string; vaga?: { profissional_id: string; inicio: string }; /** Quem sai da lista de espera quando marcar. */ espera_id?: string; /** Abre já com a repetição escolhida. */ repete?: boolean } | null>(null);
  /** Um compromisso que vai mudar de horário: a agenda abre já escolhendo o lugar. */
  muda = $state<string | null>(null);
  /** A consulta aberta de quem saiu para a arcada: é o caminho de volta. */
  consulta = $state<{ id: string; paciente: string } | null>(null);
  receita = $state<ReceitaPedida | null>(null);
  /** Abrir o fechamento do dia assim que a tela de hoje aparecer. */
  fecha = $state(false);
  /** O caixa já filtrado pelas parcelas desta pessoa. */
  caixa = $state<string | null>(null);
  /** O vídeo aberto, para andar por cima das outras telas. Quem o põe aqui é a consulta, e só então ele baixa. */
  video = $state.raw<Component | null>(null);
  /** Escrever um recado citando este paciente. */
  recado = $state<QuemMarcar | null>(null);
  /** Receber desta pessoa, sem sair da tela em que se está. */
  receber = $state.raw<ReceberPedido | null>(null);
  /** Fechar um horário da agenda, com o dia, as horas e o motivo já ditos. */
  fechar = $state<FecharPedido | null>(null);
  /** A frase que a busca passou para a conversa do Assistente. */
  assistente = $state('');
  lanca = $state<LancaPedido | null>(null);
  /** Quantos saíram do estoque: a gaveta do item abre com o número. */
  estoque = $state<{ id: string; n: number } | null>(null);
}
export const pedidos = new Pedidos();
