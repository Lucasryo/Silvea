import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

export interface Nome { id: Id; nome: string }
export type Passo = 'novo' | 'conversa' | 'marcou' | 'veio' | 'perdido';
export interface Contato {
  id: Id; nome: string; telefone: string | null; email: string | null; origem: Nome | null; indicado_por: Nome | null;
  interesse: string | null; valor: Centavos | null; passo: Passo; etapa: 'novo' | 'conversa' | 'perdido'; motivo: string | null;
  chamar_em: Dia | null; responsavel: Nome | null; paciente: Nome | null; compromisso_id: Id | null; marcado_para: Instante | null;
  criado_em: Instante; mudou_em: Instante; versao: number;
}
export interface Coluna { passo: Passo; quantos: number; valor: Centavos; itens: Contato[] }
export interface Quadro { colunas: Coluna[] }
export interface Andou { id: Id; tipo: 'anotacao' | 'ligacao' | 'mensagem' | 'etapa' | 'ligou_paciente' | 'soltou_paciente'; texto: string | null; por: string; quando: Instante }
export interface Origem { id: Id; nome: string; ativa: boolean; versao: number }
export interface DaOrigem {
  origem_id: Id | null; nome: string | null; contatos: number; marcaram: number; vieram: number; desistiram: number;
  gasto: Centavos | null; recebido: Centavos | null; custo_por_pessoa: Centavos | null;
}
export type Publico = 'aniversario' | 'sumiu' | 'orcamento_parado';
export interface Campanha {
  id: Id; nome: string; publico: Publico; dias: number; texto: string; situacao: 'rascunho' | 'preparada' | 'encerrada';
  preparada_em: Instante | null; criada_em: Instante; versao: number; na_fila: number; enviadas: number; marcaram: number;
}
export interface Previa { publico: number; sem_permissao: number; sem_telefone: number; receberam_ha_pouco: number; vao_receber: number; ficam_para_depois: number; exemplo: string }
