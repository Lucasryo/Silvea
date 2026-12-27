import type { Id, Instante } from '../nucleo/tipos';

export interface Situacao {
  /** Há fornecedor ligado neste servidor. */
  cabeca: boolean;
  /** O servidor sabe transformar som em texto. */
  ouvido: boolean;
  acordo: { aceita: boolean; por: string | null; quando: Instante } | null;
  /** Deste mês. */
  usados: number;
  sugeridas: number;
  aceitas: number;
  /** Milionésimos de dólar. Só para quem configura. */
  custo: number | null;
  teto: number;
}
export interface Pedido<T> {
  id: Id;
  situacao: 'indo' | 'pronto' | 'falhou';
  saiu: string[];
  resultado: T | null;
  erro: string | null;
  total: number;
}
export type Alerta = { tipo: 'sem_fonte' } | { tipo: 'negacao' } | { tipo: 'numero'; o_que: string } | { tipo: 'palavra'; o_que: string };
export interface Item { parte: 'queixa' | 'exame' | 'conduta' | 'orienta'; texto: string; fontes: number[]; alertas: Alerta[] }
export interface Ponto { texto: string; fontes: number[] }
export interface Frase { texto: string; de: number | null }
export interface Rascunho { itens: Item[]; sem_resposta: Ponto[]; lembretes: Ponto[]; do_profissional: number[]; frases: Frase[] }
export interface Escolha { relatorio: string | null; de: string; ate: string; quem: string | null; porque: string }

export interface Fala { de: number; ate: number; texto: string }
export interface Conversa { id: Id; atendimento_id: Id; comecou_em: Instante; parou_em: Instante | null; pedacos: { n: number; situacao: 'indo' | 'pronto' | 'falhou'; falas: Fala[] }[] }

export interface Feito {
  id: Id;
  assunto: 'organiza' | 'numeros' | 'conversa';
  quem: string;
  saiu: string[];
  situacao: Pedido<unknown>['situacao'];
  erro: string | null;
  total: number;
  aceitos: number | null;
  criado_em: Instante;
  demorou_ms: number | null;
  /** Milionésimos de dólar. */
  custo: number;
}
