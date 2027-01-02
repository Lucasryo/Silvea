/** O que o financeiro devolve. Todo valor é inteiro em centavos, e porcentagem em centésimos. */
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

export type Mes = string;
export interface Nome { id: Id; nome: string }
export interface Curto extends Nome { curto: string }

export type SituacaoOrcamento = 'rascunho' | 'enviado' | 'fechado' | 'recusado' | /** Desfeito. */ 'cancelado';
export interface Sinal { sinal: string; texto: string }
export interface OrcamentoCurto {
  id: Id;
  paciente: Nome;
  profissional_id: Id | null;
  titulo: string;
  origem: string;
  situacao: SituacaoOrcamento;
  total: Centavos;
  desconto: Centavos;
  a_pagar: Centavos;
  parcelas: number;
  /** O pacote que conta as sessões dele, com as mesmas parcelas. */
  pacote_id: Id | null;
  valido_ate: Dia | null;
  chamar_em: Dia | null;
  motivo: string | null;
  chance: number | null;
  chance_motivos: Sinal[] | null;
  criado_em: Instante;
  enviado_em: Instante | null;
  visto_em: Instante | null;
  visto_vezes: number;
  respondido_em: Instante | null;
  versao: number;
}
/** O que explica o item: texto escrito por alguém, ou o que a arcada guardou. Na tela, sempre por `detalheFalado`. */
export type Detalhe = string | { dente?: number; faces?: string[]; visita?: number } | null;
export interface ItemOrcamento { ordem: number; procedimento_id: Id | null; descricao: string; detalhe: Detalhe; quantidade: number; preco: Centavos }
export type Resposta = 'fechou' | 'pensando' | 'sem_resposta' | 'recusou';
export interface Contato { id: Id; quando: Instante; usuario: Nome | null; resposta: string; texto: string | null; chamar_em: Dia | null }
export interface Orcamento extends OrcamentoCurto {
  itens: ItemOrcamento[];
  valor_das_parcelas: Centavos[];
  contatos: Contato[];
  aprovacao: { desconto_livre: number; quem: Nome[]; /** Não há outra pessoa que aprove: quem montou aprova, e fica no histórico. */ so_quem_montou: boolean } | null;
  /** Pronta para copiar. Só depois do desconto aprovado. */
  mensagem: string | null;
}
export type Coluna = 'hoje' | 'adiante' | 'fecharam' | 'recusaram';
export interface Soma { n: number; valor: Centavos; esperado?: Centavos | null }
export type Quadro = Record<Coluna, OrcamentoCurto[]> & { somas: Record<Coluna, Soma> };

export type SituacaoGuia = 'pedida' | 'autorizada' | 'negada' | 'vencida' | 'usada';
export interface Guia {
  id: Id;
  paciente: Nome;
  convenio: Nome;
  descricao: string;
  situacao: SituacaoGuia;
  sessoes: number | null;
  usadas: number;
  pedida_em: Dia;
  dias: number;
  vence_em: Dia | null;
  recurso_ate: Dia | null;
  motivo: string | null;
  senha?: string | null;
  /** O serviço que ela cobre: a sessão desce sozinha quando o atendimento acaba. */
  procedimento_id?: Id | null;
  versao: number;
}
export interface Convenio { id: Id; nome: string; ativo: boolean; versao: number }

export type Forma = 'pix' | 'credito' | 'debito' | 'dinheiro' | 'boleto' | 'convenio' | 'transferencia';
export interface Lancamento {
  id: Id;
  tipo: 'entrada' | 'saida';
  situacao: 'previsto' | 'confirmado' | 'cancelado';
  descricao: string;
  categoria: string;
  valor: Centavos;
  taxa: Centavos;
  forma: Forma | null;
  vence_em: Dia;
  dia: Dia;
  atrasado: boolean;
  confirmado_em: Instante | null;
  /** Quem confirmou foi o banco da clínica, e não uma pessoa. */
  pelo_banco?: boolean;
  paciente: Nome | null;
  convenio: Nome | null;
  orcamento_id: Id | null;
  parcela: number | null;
  parcelas: number | null;
  /** Quanto deste dinheiro já voltou para quem pagou. */
  devolvido?: Centavos;
  /** O que já foi abatido antes de receber. `valor` já vem sem isto. */
  desconto?: Centavos;
  /** É uma devolução daquele pagamento. */
  estorno_de?: Id | null;
  /** É parte de um pagamento dividido em formas. */
  parte_de?: Id | null;
  /** É o que faltou daquela conta, paga a menos. */
  resto_de?: Id | null;
  /** É o que sobrou daquela conta: crédito da pessoa. */
  credito_de?: Id | null;
  cancelado_motivo: string | null;
  /** O mês do pagamento já fechou: em vez de cancelar, o dinheiro saiu neste dia. */
  acerto?: { id: Id; dia: Dia; valor: Centavos } | null;
  versao: number;
}
export interface SomasCaixa { entrou: Centavos; saiu: Centavos; a_entrar: Centavos; a_sair: Centavos; taxas: Centavos }

export interface SemRegra { id: Id; dia: Dia; paciente: string | null; procedimento_id: Id; procedimento: string | null; convenio_id: Id | null; valor: Centavos }
/** `sozinho` nasceu de um pagamento que mudou, ou do saldo do mês de antes, e não de alguém. */
export interface Ajuste { id: Id; valor: Centavos; motivo: string; por: string | null; em: Instante; sozinho?: boolean }
export interface Repasse {
  profissional: Curto;
  produzido: Centavos;
  nao_entrou: Centavos;
  retido: Centavos;
  descontos: Centavos;
  base: Centavos;
  repasse: Centavos;
  fica: Centavos;
  ajuste: Centavos;
  a_receber: Centavos;
  linhas: number;
  ajustes: Ajuste[];
  sem_regra: SemRegra[];
}
/** Atendimento feito que não virou produção. `conta` entra com um toque; `convenio` se responde em Convênios. */
export interface ForaDaConta { id: Id; dia: Dia; paciente: string; servico: string; profissional: Curto; valor: Centavos | null; porque: 'conta' | 'convenio'; convenio: string | null }
export interface Repasses { mes: Mes; fechado: { id: string; em: Instante; por: string | null } | null; total: Centavos; itens: Repasse[]; fora_da_conta?: { n: number; soma: Centavos; convenio: number; itens: ForaDaConta[] } }
export type TipoRegra = 'percentual' | 'fixo';
export interface LinhaRepasse {
  id: Id;
  dia: Dia;
  paciente: Nome;
  procedimento: Nome;
  convenio: Nome | null;
  valor: Centavos;
  desconto: Centavos;
  desconto_nome: string | null;
  taxa: Centavos;
  situacao: 'recebido' | 'aguarda' | 'glosa';
  entrou: boolean;
  conta_em: Mes | null;
  explicacao: string | null;
  base: Centavos;
  regra: { id: Id; nome: string; tipo: TipoRegra; valor: number; de: Dia } | null;
  repasse: Centavos;
  retido: Centavos;
  conta: string;
  versao: number;
}
export interface Regra { id: Id; profissional_id: Id; procedimento_id: Id | null; convenio_id: Id | null; particular: boolean; tipo: TipoRegra; valor: number; de: Dia; ate: Dia | null }

export interface Par { valor: Centavos; antes: Centavos }
/** `variacao` é por dia aberto, em centésimos. */
export interface Numero extends Par { variacao: number | null; partes: (Par & { nome: string })[] }
export interface Horas { abertas_min: number; ocupadas_min: number; ocupacao: number; horarios: number; faltas: number }
export interface Atende extends Curto, Horas { antes: Horas }
export interface Previsto { valor: Centavos; atrasado: Centavos }
export interface Direcao {
  mes: Mes;
  ate: Dia | null;
  antes_ate: Dia | null;
  acabou: boolean;
  dias_abertos: Par;
  /** Quanto entrou por dia aberto, agora e no mês anterior. */
  por_dia: Par;
  entrou: Numero;
  saiu: Numero;
  taxas: Par;
  sobra: Par;
  hoje: { entrou: Centavos; saiu: Centavos } | null;
  vai_entrar: Previsto;
  vai_sair: Previsto;
  previsao: Centavos;
  meta: { mes: Mes; valor: Centavos; versao: number; falta: Centavos } | null;
  dias: { dia: Dia; entrou: Centavos }[];
  agenda: Horas & { antes: Horas; profissionais: Atende[] };
  orcamentos_parados: { n: number; valor: Centavos; maiores: { id: Id; paciente: string; titulo: string; valor: Centavos; dias: number }[] };
  autorizacoes: { esperando: number; vencendo: number; negadas: number; mais_antigas: { id: Id; paciente: string; convenio: string; descricao: string; dias: number }[] };
}

/** Qual parcela é. O que faltou de uma conta paga a menos não é parcela nova. */
export const qualParcela = (l: { parcela: number | null; parcelas: number | null; resto_de?: Id | null }, antes = 'parcela '): string =>
  l.resto_de ? 'o que faltou' : l.parcelas && l.parcelas > 1 ? `${antes}${l.parcela} de ${l.parcelas}` : '';
