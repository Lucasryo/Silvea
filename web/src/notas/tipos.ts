import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

export type Situacao = 'rascunho' | 'na_fila' | 'emitida' | 'recusada' | 'cancelada' | 'substituida';
export interface Lugar { ibge: string; cep: string; rua: string; numero: string; complemento?: string; bairro: string }
/** Para quem é a nota. */
export interface Tomador { nome: string; documento: string; email?: string; telefone?: string; endereco?: Lugar }
export interface Nota {
  id: Id;
  situacao: Situacao;
  /** 1 é de verdade, 2 é o ambiente de teste do governo. Só existe depois de numerada. */
  ambiente: 1 | 2 | null;
  serie: number | null;
  numero: number | null;
  paciente_id: Id | null;
  paciente: string | null;
  tomador: Tomador;
  valor: Centavos;
  competencia: Dia;
  descricao: string;
  substitui: Id | null;
  substitui_codigo: string | null;
  substituida_por: Id | null;
  chave: string | null;
  numero_nfse: string | null;
  emitida_em: Instante | null;
  recusa_codigo: string | null;
  recusa_texto: string | null;
  cancelada_em: Instante | null;
  cancelada_motivo: string | null;
  saindo: boolean;
  criada_em: Instante;
  lancamentos: Id[];
  versao: number;
}
export interface PorFazer { id: Id; dia: Dia; descricao: string; valor: Centavos; paciente_id: Id | null; paciente: string | null; pagador: string | null; falta_cpf: boolean }

export interface Falta { o_que: 'respostas' | 'cnpj' | 'municipio' | 'certificado' | 'emissor'; texto: string; acao: string }
export interface Config {
  ambiente: 1 | 2;
  serie: number;
  simples: 'nao' | 'mei' | 'me_epp';
  simples_apuracao: number | null;
  regime_especial: number;
  servico: string;
  servico_municipal: string | null;
  /** Centésimos de por cento, como os três tributos. */
  aliquota: number | null;
  tributos_federais: number;
  tributos_estaduais: number;
  tributos_municipais: number;
  leva_inscricao: boolean;
  descricao: string | null;
  versao: number;
}
export interface Respostas { config: Config | null; falta: Falta[]; servicos: { codigo: string; nome: string }[] }
