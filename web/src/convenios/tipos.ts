import type { Mes, Nome } from '../dinheiro/tipos';
import type { Centavos, Dia, Id } from '../nucleo/tipos';

export type Parada = 'feito' | 'enviado' | 'negado' | 'pago';
export interface Feito { n: number; valor: Centavos; passou: number; perto: number; primeiro: Dia | null; sem_senha: number }
export interface Enviado { n: number; valor: Centavos; passou: number; atrasado: Centavos; primeiro: Dia | null }
export interface Pago { n: number; valor: Centavos; ultimo: Dia | null }
export interface Negado { n: number; valor: Centavos; passou: number; perto: number; primeiro: Dia | null; contestado: number; sem_resposta: number; perdido: Centavos }
export interface Linha { id: Id; nome: string; ativo: boolean; dia_entrega: number | null; sem_prazo: boolean; feito: Feito | null; enviado: Enviado | null; pago: Pago | null; negado: Negado | null }
/** Visitas que acabaram e ninguém cobrou, juntas pelo que a ficha diz e pelo tipo. */
export interface Solta { texto: string | null; convenio_id: Id | null; convenio: string | null; tipo_id: Id; tipo: string; n: number; procedimento_id: Id | null }
export interface Caminho { hoje: Dia; convenios: Linha[]; soltas: Solta[] }

export interface Conta {
  id: Id; dia: Dia; paciente: Nome; servico: string; codigo: string | null; profissional: string; valor: Centavos;
  senha: string | null; sem_senha: boolean; papel: string | null; envia_ate: Dia | null; enviada_em: Dia | null;
  protocolo: string | null; paga_ate: Dia | null; recebido_em: Dia | null; versao: number;
}

export type Motivo = 'falta_senha' | 'senha_vencida' | 'carteirinha' | 'dados' | 'fora_do_prazo' | 'papel' | 'nao_cobre' | 'repetido' | 'pagou_menos' | 'outro';
export type SituacaoGlosa = 'aberta' | 'recorrida' | 'recuperada' | 'perdida';
export interface Glosa {
  id: Id; convenio: Nome; paciente: Nome; servico: string; codigo: string | null; profissional: string; dia: Dia; senha: string | null;
  protocolo: string | null; enviada_em: Dia | null; motivo: Motivo; texto: string | null; valor: Centavos; soube_em: Dia; contesta_ate: Dia | null;
  faltam: number | null; situacao: SituacaoGlosa; recurso: string | null; recorreu_em: Dia | null; responde_ate: Dia | null; respondida_em: Dia | null;
  recuperado: Centavos; vezes: number; vezes_voltou: number; versao: number;
}

export interface ServicoDele {
  procedimento_id: Id; nome: string; tabela: Centavos; pede_senha: boolean; papel: string | null; codigo: string | null;
  /** Da tabela 87 do TISS. Sem ela, com código, vale a TUSS. */
  tabela_tiss: string | null;
  /** `consulta`, ou o tipo de atendimento da guia de serviço. Nulo é pelo nome do serviço. */
  guia: string | null;
  /** Nulo com data é o preço da tabela da clínica; nulo sem data, ou zero, é que falta o valor. */
  preco: Centavos | null; desde: Dia | null; depois: Centavos | null; depois_em: Dia | null;
}
export interface Retencao { nome: string; por: number }
export interface Ficha {
  id: Id; nome: string; ativo: boolean; tambem: string[]; contato: string | null; dia_entrega: number | null; enviar_em: number | null; contestar_em: number | null;
  responde_em: number | null; paga_em: number | null; dias_uteis: boolean; cai_no_util: boolean; contrato_em: Dia | null; observacao: string | null;
  /** O que a guia pede e é igual em todas. */
  registro_ans: string | null; codigo_na_operadora: string | null; tipo_consulta: string | null;
  /** O imposto que ele retém, em centésimos de por cento, como a clínica informou. */
  retencoes: Retencao[];
  aniversario: Dia | null; versao: number; servicos: ServicoDele[]; motivos: { motivo: Motivo; vezes: number; valor: Centavos; voltou: Centavos }[]; mudaram?: number;
}

export type Falta = 'cadastro' | 'carteirinha_vencida' | 'carteirinha' | 'senha';
export interface Aviso {
  convenio: string; convenio_id: Id | null; dia: Dia; servico: string; procedimento_id: Id | null; nao_cobra: boolean; validade: Dia | null; carteirinha: boolean;
  pede_senha: boolean; papel: string | null; feita: boolean; senha: string | null;
  autorizacao: { id: Id; descricao: string; sessoes: number | null; restam: number | null; vence_em: Dia | null } | null;
  pedida: boolean; venceu: Dia | null; falta: Falta[];
}
export type Quando = Mes | '';

/** O que o convênio diz de cada linha feita por ele. */
export type Situacao = 'feito' | 'enviado' | 'pago' | 'negado';
export interface LinhaDele {
  id: Id; dia: Dia; paciente: Nome; servico: string; profissional: string; valor: Centavos; recebido: Centavos; negado: Centavos; situacao: Situacao;
  compromisso_id: Id | null; senha: string | null; enviada_em: Dia | null; protocolo: string | null; paga_ate: Dia | null; recebido_em: Dia | null;
}
export interface Numeros {
  de: Dia; ate: Dia; consultas: number; pacientes: number; faltas: number; atendimentos: number; faturado: Centavos; recebido: Centavos; em_aberto: Centavos; negado: Centavos;
  ticket_medio: Centavos | null; dias_ate_pagar: number | null; dias_do_atendimento: number | null; fichas: number;
}
/** Fichas antigas com o convênio só escrito, juntas pelo que está escrito. */
export interface AVincular { texto: string; fichas: number; sugestao: Nome | null }
