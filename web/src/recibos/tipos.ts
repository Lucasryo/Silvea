import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

export interface Recibo {
  id: Id;
  tipo: 'recibo' | 'estorno';
  /** Por clínica e por ano, sem buraco: `2026/00017`. */
  numero: string;
  paciente_id: Id | null;
  paciente: string | null;
  pagador: string;
  pagador_cpf: string | null;
  valor: Centavos;
  pago_em: Dia;
  emitido_em: Instante;
  emitido_por: string | null;
  cancelado_em: Instante | null;
  cancelado_motivo: string | null;
  refaz: Id | null;
  refeito_por: Id | null;
  lancamentos: Id[];
  versao: number;
  /** O papel saiu no nome de quem não recebeu. Ele não muda: cancela e faz de novo. */
  recebeu_outro?: { diz: string; foi: string } | null;
}
/** Quem recebeu: o CNPJ do dia ou, no CPF, quem atendeu. Sem pessoa nem CNPJ, ninguém disse quem foi. O número do CPF só sai no papel. */
export interface Recebeu { cnpj: string | null; profissional_id: Id | null; nome: string | null; falta_cpf: boolean }
export interface Pagador { nome: string; cpf: string | null }
export interface PagoNoAno { lancamento_id: Id; dia: Dia; descricao: string; profissional: string | null; recibo: string | null; valor: Centavos; pagador: string; cpf: string | null; recebeu?: Recebeu[] }
export interface DoAno { ano: number; pagadores: (Pagador & { total: Centavos })[]; itens: PagoNoAno[] }

/** O que o papel precisa saber de um pagamento. Serve ao caixa, ao balcão e à ficha. */
export interface Pago { id: Id; valor: Centavos; dia: Dia; paciente: { id: Id; nome: string } | null; volta?: boolean; /** Outras contas pagas no mesmo dinheiro: um recibo só. */ mais?: Id[]; /** Pago com o crédito que a pessoa tinha: nada entrou agora. */ credito?: boolean }
