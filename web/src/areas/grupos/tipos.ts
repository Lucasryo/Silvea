import type { Dia, Id, Instante } from '../../nucleo/tipos';

/** O contrato é a parte Grupos de docs/API-AREAS.md. */
export interface Grupo { id: Id; nome: string; onde: string | null; contato: string | null; telefone: string | null; situacao: 'ativo' | 'encerrado'; versao: number; pessoas: number }
export interface PlanoDaPessoa { id: Id; situacao: 'rascunho' | 'valendo'; kcal: number | null }
/** As três últimas só vêm para quem lê prontuário. */
export interface Pessoa { paciente: { id: Id; nome: string; nascimento: Dia | null }; entrou_em: Instante; ultima_avaliacao?: { quando: Instante; peso: number | null } | null; plano?: PlanoDaPessoa | null; rascunho?: { id: Id; kcal: number | null } | null }
export interface GrupoAberto extends Omit<Grupo, 'pessoas'> { pessoas: Pessoa[] }
export interface Meta { paciente: { id: Id; nome: string }; quando: Instante | null; kcal: number | null; repouso: number | null; falta: string | null }
export interface Metas { itens: Meta[]; formula: string; fonte: string }
export interface Aviso { refeicao_id: Id; item_id: Id; alimento: string; por: string; alergia: string }
export interface Feito { paciente: { id: Id; nome: string }; plano_id: Id; kcal: number | null; avisos: Aviso[] }
