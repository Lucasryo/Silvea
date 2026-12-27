import type { Dia, Id, Instante } from '../nucleo/tipos';
export type Forma = 'texto' | 'numero' | 'dinheiro' | 'porcento' | 'minutos' | 'dia' | 'hora';
export type Celula = string | number | null;
export interface Coluna { nome: string; tipo: Forma }
export interface Tabela { colunas: Coluna[]; linhas: Celula[][]; total: Celula[] | null; cortada: boolean }
export interface Relatorio extends Tabela { id: string; nome: string; de: Dia; ate: Dia; definicoes: string[] }
export interface Modelo { id: string; grupo: string; nome: string; diz: string; por_profissional: boolean }
export interface Periodo { de: Dia; ate: Dia }
export interface NumeroDoDia { chave: string; grupo: string; nome: string; diz: string; tipo: Forma; dia: number | null; acumulado: number | null }
export interface Mexida { quando: Instante; quem: string | null; acao: string; alvo: string; alvo_id: Id | null; motivo: string | null }
export interface Anotacao { id: Id; texto: string; de: string; criado_em: Instante; minha: boolean }
export interface Rdo {
  dia: Dia;
  hoje: Dia;
  fechado_em: Instante | null;
  numeros: NumeroDoDia[];
  tabelas: Partial<Record<'atendimentos' | 'recebido' | 'producao', Tabela>>;
  mudou: { chave: string; nome: string; tipo: Forma; era: number | null; agora: number | null }[];
  por_quem: Mexida[];
  anotacoes: Anotacao[];
  /** Quem já está na clínica: em consulta ou esperando. */
  aqui?: { atendimento: number; chegou: number };
}
export interface Opiniao {
  id: Id;
  quando: Instante;
  nota: number;
  texto: string | null;
  paciente_id: Id | null;
  paciente: string | null;
  telefone: string | null;
  profissional: string;
  tratada_em: Instante | null;
  tratada_por: string | null;
  tratamento: string | null;
  versao: number;
}
export interface Opinioes { respostas: number; nps: number | null; notas: number[]; so_a_nota: boolean; itens: Opiniao[]; cursor: Id | null }
