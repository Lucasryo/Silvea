import type { Dia, Id, Instante } from '../nucleo/tipos';

/** O contrato é docs/API-AREAS.md. */
export type AreaId = 'medica' | 'odonto' | 'nutricao' | 'veterinaria' | 'psicologia' | 'fisioterapia' | 'fono' | 'terapia_ocupacional' | 'estetica' | 'podologia';
export interface Area { id: AreaId; nome: string; texto: string; conselho: string[] | string | null; modulos: string[]; escolhida: boolean }
export interface Areas { itens: Area[]; ordem?: AreaId[]; minha: AreaId | null; mais: AreaId[]; versao?: number }

export interface Campo { id: string; nome: string; curto: string; tipo: 'numero' | 'escolha' | 'escala' | 'lado' | 'texto' | 'dia'; unidade: string | null; min: number | null; max: number | null; casas: number | null; opcoes: { v: string | number; t: string }[]; ajuda: string | null; comum?: { especie: string; de: number; ate: number; fonte: string }[] }
export interface Conta { id: string; nome: string; unidade: string | null; casas: number | null; formula: string; fonte: string }
export interface Ficha { id: string; area: AreaId; areas?: AreaId[]; nome: string; texto: string; partes: { nome: string; campos: Campo[] }[]; contas: Conta[]; linhas: string[]; credito?: string | null; /** A enfermagem também preenche esta: sinais, peso e triagem. */ enfermagem?: boolean }
export interface Lados { d?: number | null; e?: number | null }
export type Valor = number | string | Lados;
export type Valores = Record<string, Valor>;
export interface Contado { contas: Record<string, number | string | null>; faltou: Record<string, string>; avisos?: string[] }
export interface Avaliacao extends Contado { id: Id; ficha: string; quando: Instante; por: string; valores: Valores; nota: string | null; atendimento_id: Id | null; pode_mudar?: boolean; versao: number }
export interface Linha { id: string; nome: string; unidade: string | null; pontos: { em: Instante; v: number }[] }

export type Especie = 'cao' | 'gato' | 'ave' | 'roedor' | 'coelho' | 'reptil' | 'cavalo' | 'bovino' | 'outro';
/** O animal que morreu. A ficha fica para leitura. */
export interface Obito { quando: Dia; como: 'natural' | 'eutanasia' | 'outro'; nota?: string | null; por?: string; versao?: number }
export interface TutorCurto { id: Id; nome: string; telefone: string | null }
export interface Tutor extends TutorCurto { cpf: string | null; email: string | null; endereco: string | null; animais: { id: Id; nome: string; especie: Especie; obito?: Obito | null }[]; versao: number }
export interface Animal { paciente_id: Id; tutor: TutorCurto; especie: Especie; raca: string | null; sexo: 'macho' | 'femea' | null; castrado: boolean | null; pelagem: string | null; microchip: string | null; porte: string | null; nascimento: Dia | null; nascimento_estimado: boolean; peso: { kg: number; em: Instante } | null; obito?: Obito | null; versao: number }

export interface Cuidado { id: Id; texto: string; a_cada_h: number; ultimo: { quando: Instante; por: string; nota: string | null } | null; proximo: Instante; /** O que o texto deste cuidado cita e está na alergia do animal. */ alergia?: string[] }
export interface Internado { id: Id; paciente: { id: Id; nome: string; especie: Especie; tutor: TutorCurto; alergias?: string[] }; box: string; desde: Instante; motivo: string; por: string; cuidados: Cuidado[]; alta: { quando: Instante; por: string; nota: string } | null; versao: number }

export interface Dose { id: Id; vacina: string; dose: string | null; aplicada_em: Dia; lote: string | null; fabricante: string | null; validade: Dia | null; local: string | null; por: string | null; fora: boolean; proxima_em: Dia | null; /** Só no dia em que foi anotada. */ pode_apagar?: boolean; versao: number }
export interface Vencendo { id: Id; paciente: { id: Id; nome: string }; tutor?: TutorCurto | null; telefone: string | null; /** Vazia para quem não lê prontuário, quando o paciente é gente. */ vacina: string | null; dose: string | null; proxima_em: Dia; mensagem: string }

export type TipoPrevencao = 'vermifugo' | 'pulgas' | 'carrapato' | 'outro';
export interface Prevencao { id: Id; paciente_id: Id; tipo: TipoPrevencao; produto: string; dado_em: Dia; peso_kg: number | null; proxima_em: Dia | null; por: string | null; em_casa: boolean; pode_apagar: boolean; versao: number }
export interface PrevencaoVencendo { id: Id; paciente: { id: Id; nome: string }; tutor?: TutorCurto | null; telefone: string | null; tipo: TipoPrevencao; produto: string; proxima_em: Dia; atrasada?: boolean; mensagem: string }

export interface Sessao { id: Id; n: number; quando: Instante; atendimento_id: Id | null; como: 'feita' | 'faltou' | 'desmarcou'; nota: string | null }
export interface Tratamento { id: Id; paciente_id: Id; paciente?: { id: Id; nome: string }; nome: string; area: string | null; total: number; feitas: number; faltas: number; objetivo: string | null; profissional: { id: Id; nome: string } | null; situacao: 'andando' | 'terminado' | 'parado'; sessoes: Sessao[]; metas?: { total: number; alcancadas: number }; versao: number }

export interface Sigilosa { id: Id; de: { id: Id; nome: string }; minha: boolean; quando: Instante; versao: number; texto?: string }

export interface Ponto { id: Id; x: number; y: number; produto: string; lote: string | null; validade: Dia | null; quantidade: number | null; unidade: 'U' | 'ml'; plano: string | null; nota: string | null }
export interface Aplicacao { id: Id; quando: Instante; por: string; desenho: 'rosto' | 'corpo'; pontos: Ponto[]; somas: { produto: string; unidade: string; total: number }[]; limites?: { produto: string; maximo: number; unidade?: 'U' | 'ml' }[]; avisos?: string[]; atendimento_id: Id | null; versao: number }
