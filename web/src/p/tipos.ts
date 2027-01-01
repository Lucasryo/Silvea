import type { AreaId } from '../areas/tipos';
import type { Compras, Cozinha, Refeicao } from '../areas/nutricao/tipos';
import type { Detalhe } from '../dinheiro/tipos';
import type { Centavos, Dia, Id, Instante, ItemReceita, Situacao } from '../nucleo/tipos';

export interface Assinatura { nome: string; traco?: string }
export interface Alergia { substancia: string; reacao?: string }
export type Ajuda = 'letra' | 'calma' | 'roda' | 'libras';
export interface Respostas {
  dados_certos: boolean;
  cadastro: { nome?: string; telefone?: string; email?: string; convenio?: string };
  motivo?: string | null;
  conta?: string | null;
  alergia?: 'nao' | 'sim' | 'nsei' | null;
  alergias: Alergia[];
  sem_remedio: boolean;
  remedios: string[];
  autorizacao?: Assinatura | null;
  chamar?: string | null;
  ajudas: Ajuda[];
  /** As da profissão, pelo id da pergunta. */
  perguntas?: Record<string, Resposta>;
}
export type Resposta = string | number | boolean;
/** O que a profissão pergunta a mais. Quem define é o servidor, e nenhuma é obrigatória. */
export interface Pergunta {
  id: string;
  texto: string;
  tipo: 'escolha' | 'texto' | 'numero' | 'sim_nao' | 'escala';
  /** Vale pelo motivo da visita. */
  principal: boolean;
  opcoes?: { id: string; texto: string }[];
  de?: number;
  ate?: number;
  unidade?: string;
}
/** A quem ligar antes da consulta. Só na psicologia. */
export interface Apoio { texto: string; telefones: { nome: string; numero: string; texto: string }[] }
export interface Vez {
  /** A de quem vai atender: diz se é consulta ou sessão. */
  area: AreaId;
  jeito: 'sozinho' | 'equipe';
  por_video: boolean;
  /** Primeiro nome de quem responde pelo animal. O nome do paciente é o do animal. */
  tutor: string | null;
  situacao: Situacao;
  inicio: Instante;
  profissional: string;
  tipo: string;
  duracao_min: number;
  /** O que fazer antes de vir. Vem nulo depois da chegada. */
  preparo: string | null;
  chegou_em: Instante | null;
  atraso_min?: number | null;
  /** A agenda corre atrasada, e a pessoa ainda não saiu de casa. */
  casa_atrasada_min?: number | null;
  posicao?: number | null;
  previsao?: Instante | null;
  /** Foi a própria pessoa quem desmarcou, e o horário ainda não passou. */
  pode_voltar?: boolean;
  quer_outro?: boolean;
  /** Chamaram na televisão da sala. */
  chamado?: { quando: Instante; sala: string | null } | null;
  /** A consulta particular, quando a clínica deixa pagar por aqui. O código só vem depois que a pessoa pede. */
  a_pagar?: ContaDaVez | null;
}
export interface PixDaCasa { /** O banco da clínica conta quando cair. */ sozinho?: boolean; codigo: string; nome: string; qr: { lado: number; traco: string } }
export interface ContaDaVez { valor: Centavos; pago: boolean; /** Já entrou uma parte: `valor` é o que falta. */ entrou?: Centavos; /** Pagou a mais em algum dia: é da pessoa. */ credito?: Centavos; pix: PixDaCasa | null }
export interface Pre extends Vez {
  respostas: Partial<Respostas>;
  /** A clínica já tem respostas, escritas em outro aparelho. Elas não vêm para este. */
  guardadas?: boolean;
  enviada_em: Instante | null;
  conferida: boolean;
  versao: number;
  cadastro: { nome: string; telefone_final: string | null; email: string | null; convenio: string | null };
  termo: string;
  perguntas: Pergunta[];
  apoio: Apoio | null;
}
export interface Papel {
  tipo: string;
  titulo: string;
  texto: string;
  situacao: 'emitido' | 'aguarda_paciente' | 'assinado';
  emitido_em: Instante;
  assinado_em: Instante | null;
  assinado_por: string | null;
  profissional: { nome: string; conselho: string | null } | null;
  pdfs?: Pdf[];
}
export interface Orcamento {
  titulo: string;
  situacao: 'enviado' | 'fechado';
  total: Centavos;
  desconto: Centavos;
  parcelas: number;
  valido_ate: Dia | null;
  profissional: string | null;
  itens: { descricao: string; detalhe: Detalhe; quantidade: number; preco: Centavos }[];
  resposta: { resposta: Vontade; texto?: string | null } | null;
  /** A próxima parcela, depois que a clínica fechou. Sem chave Pix cadastrada, só o valor e o dia. */
  a_pagar?: { valor: Centavos; vence_em: Dia; parcela: number | null; parcelas: number | null; /** É o que faltou de uma parcela paga a menos. */ resto?: boolean; pix: PixDaCasa | null } | null;
}
export type Vontade = 'quero' | 'pensando' | 'nao_quero';
/** Folha com assinatura digital, que a farmácia ou a empresa confere no próprio arquivo. */
export interface Pdf { folha: number; titulo: string }
export interface Receita { assinada_em: Instante; itens: ItemReceita[]; profissional: { nome: string; conselho: string | null }; pdfs?: Pdf[]; /** Alguma folha só vale no papel que a clínica entregou. */ no_papel?: boolean; /** Prescrição da psicologia: não é remédio. */ cuidado?: boolean }
export interface Opiniao { profissional: string; quando: Instante; nota: number | null; texto: string | null }
export interface PlanoDoDia {
  nome: string;
  por: { nome: string; conselho: string | null };
  de: Dia | null;
  ate: Dia | null;
  orientacoes: string | null;
  refeicoes: Refeicao[];
  compras: Compras;
  compras_dias: number;
  receitas: Pick<Cozinha, 'id' | 'nome' | 'rende' | 'ingredientes' | 'preparo' | 'minutos'>[];
}
export interface EmCasa {
  nome: string;
  recado: string | null;
  de: Dia;
  ate: Dia | null;
  dia: Dia;
  por: { nome: string; conselho: string | null };
  hoje: { id: Id; tipo: 'fazer' | 'registrar'; nome: string; como: string | null; quantas: string | null; vezes_por_dia: number; pergunta: 'dor' | 'humor' | 'livre' | null; marcas: { id: Id; vez: number; quando: Instante; nota: number | null; texto: string | null }[] }[];
  semana: { dia: Dia; feitos: number; total: number }[];
  proximo_dia: Dia | null;
}
export type Aberto = { expira_em: Instante; paciente: string; encarregado_dados?: string | null; telefone?: string | null } & (
  | { assunto: 'documento'; documento: Papel }
  | { assunto: 'receita'; receita: Receita }
  | { assunto: 'plano_alimentar'; plano_alimentar: PlanoDoDia }
  | { assunto: 'para_casa'; para_casa: EmCasa }
  | { assunto: 'orcamento'; orcamento: Orcamento }
  | { assunto: 'preconsulta'; preconsulta: Pre }
  | { assunto: 'chegada'; chegada: Vez }
  | { assunto: 'opiniao'; opiniao: Opiniao }
  | { assunto: 'agendar'; agendar: Marcar }
);
export interface Marcar {
  tipos: { id: Id; nome: string; duracao_min: number; preparo: string | null; profissionais: { id: Id; nome: string }[] }[];
  marcados: { id: Id; inicio: Instante; tipo: string; profissional: string }[];
}
