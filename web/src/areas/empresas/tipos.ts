import type { Norma } from '../../vigilancia/dados';
import type { Dia, Id, Instante } from '../../nucleo/tipos';

/** O contrato é a parte Empresas de docs/API-AREAS.md. */
export type TipoEmpresa = 'restaurante' | 'industria' | 'escola' | 'hospital' | 'outro';
export interface Empresa {
  id: Id; nome: string; cnpj: string | null; tipo: TipoEmpresa; endereco: string | null; contato: string | null; telefone: string | null; email: string | null; horas_mes: number | null; responsavel_tecnica: boolean;
  situacao: 'ativa' | 'encerrada'; versao: number; ultima_visita: { id: Id; dia: Dia; situacao: 'rascunho' | 'fechada'; conforme_pct: number | null; sem_resposta: number } | null; abertas: number; vencidas: number;
}
export interface ItemDoRoteiro { id: string; texto: string; onde: string | null }
export interface GrupoDoRoteiro { id: string; nome: string; itens: ItemDoRoteiro[] }
export interface Roteiro { id: string; nome: string; vale: string | null; tipos: TipoEmpresa[]; norma: Norma; grupos: GrupoDoRoteiro[] }
export type Vale = 'sim' | 'nao' | 'nao_se_aplica';
export interface Resposta { item_id: string; vale: Vale; nota: string | null; quem: string | null; ate: Dia | null }
export interface Somas { conforme_pct: number | null; sim: number; nao: number; nao_se_aplica: number; sem_resposta: number }
export interface Conta extends Somas { por_grupo: (Somas & { id: string; nome: string })[] }
export interface Pendencia { id: Id; empresa: { id: Id; nome: string }; visita_id: Id | null; item_id: string | null; onde: string | null; texto: string; quem: string; ate: Dia; situacao: 'aberta' | 'resolvida'; vencida: boolean; resolvida_em: Instante | null; versao: number }
export interface Visita {
  id: Id; empresa: { id: Id; nome: string }; dia: Dia; roteiro: Roteiro; situacao: 'rascunho' | 'fechada'; respostas: Resposta[]; texto: string | null; conta: Conta;
  anterior: { id: Id; dia: Dia; conforme_pct: number | null; melhoraram: string[]; pioraram: string[] } | null; pendencias: Pendencia[]; por: { nome: string; conselho: string | null }; fechada_em: Instante | null; versao: number;
}
export interface VisitaCurta { id: Id; dia: Dia; roteiro: string; situacao: 'rascunho' | 'fechada'; conforme_pct: number | null; sem_resposta: number; por: string; versao: number }
export const TIPOS: Record<TipoEmpresa, string> = { restaurante: 'Restaurante', industria: 'Indústria', escola: 'Escola', hospital: 'Hospital', outro: 'Outro' };
