import { reais } from '../nucleo/dinheiro';
import { plural } from '../nucleo/texto';
import { diaCurto } from '../nucleo/tempo';
import type { Centavos, Dia, Id, Instante } from '../nucleo/tipos';

/** O que o fornecedor cobra sozinho de cada clínica. A Silvea não suspende ninguém: marcar para leitura é escolha de uma pessoa. */
export interface Assinante {
  clinica: Id; nome: string; situacao: 'espera' | 'marcada' | 'ativa' | 'atrasada' | 'cancelada'; plano: string; valor: Centavos; valor_contrato: Centavos; como: 'cartao' | 'boleto' | null; final: string | null;
  cobra_em: Dia | null; pago_ate: Dia | null; cancela_em: Dia | null; atrasada_desde: Dia | null; dias_atraso: number; pode_leitura: boolean; leitura_em: Instante | null; so_leitura: boolean; volta_para?: Centavos | null; volta_em?: Dia | null; /** Quantas pessoas ela paga além das do plano. */ a_mais: number; /** A troca para menos, já marcada. */ troca: { plano: string; a_mais: number; valor: Centavos; em: Dia } | null; falhas: number; /** Por que a última conversa com o Stripe não deu certo. */ falhou_porque?: string | null; visto_em: Instante | null; versao: number;
  /** O preço que sobe depois dos 30 dias de aviso. `avisados` é quantas pessoas de lá receberam a carta. */ aumento?: { de: Centavos; para: Centavos; em: Dia; avisados: number } | null;
  /** O que mexeu no dinheiro sem passar por aqui. `devolvida`: voltou um mês, e ela segue pagando. `encerrada`: pagou depois de encerrada. */ /** `parte`: voltou um pedaço de um mês. */ olhar?: 'devolvida' | 'encerrada' | 'parte' | null;
  devolver?: { pagas: Paga[]; pedidas: Pedida[] };
}
/** `valor` é o que ainda dá para devolver; `devolvido`, o que já voltou. */
export interface Paga { id: string; valor: Centavos; devolvido?: Centavos | null; em: Dia; /** Uma compra, a primeira ou a diferença de uma troca de plano, ainda nos 7 dias dela. */ no_prazo: boolean }
export interface Pedida { valor: Centavos; situacao: 'pedida' | 'feita' | 'recusada'; porque: string | null; motivo: string; em: Dia | Instante }
/** O que vai junto do pedido de cada coisa que se faz. */
export interface Junto { aviso?: string; faturas?: string[]; motivo?: string; codigo?: string }
export interface Assinantes { ligada: boolean; dias_para_leitura: number; itens: Assinante[] }
export type Faz = 'leitura' | 'desiste' | 'valor' | 'cancela' | 'conferir' | 'devolve' | 'mantem' | 'visto';

/** O contrato mudou e o cartão ainda paga o de antes. O aumento já avisado não conta: ele entra sozinho no dia. */
export const valorVelho = (a: Assinante): boolean => !a.aumento && ['marcada', 'ativa', 'atrasada'].includes(a.situacao) && a.valor !== a.valor_contrato;
/** Uma ou duas falhas são a internet de lá. Três seguidas já pedem que alguém olhe. */
export const semResposta = (a: Pick<Assinante, 'falhas'>): boolean => a.falhas >= 3;
/** Falta alguém decidir algo. O resto anda sozinho. */
export const pede = (a: Assinante): boolean => semResposta(a) || !!a.olhar || naoVoltou(a) || (a.pode_leitura && !a.leitura_em && !a.so_leitura) || valorVelho(a);
/** O que se pediu de uma vez na última devolução. */
const ultimas = (a: Assinante): Pedida[] => (a.devolver?.pedidas ?? []).filter((p, _, v) => p.em === v[0]!.em);
/** O banco recusou algo da última devolução pedida: a pessoa ainda não recebeu. */
export const naoVoltou = (a: Assinante): boolean => ultimas(a).some((p) => p.situacao === 'recusada');
/** O que dizer depois de pedir a devolução: só fala em dinheiro de volta quando o Stripe aceitou. */
export function depoisDeDevolver(a: Assinante): { t: string; ruim: boolean } {
  if (naoVoltou(a)) return { t: 'não é mais cobrada, mas a devolução não passou: o dinheiro segue com a Silvea', ruim: true };
  if (ultimas(a).some((p) => p.situacao === 'pedida')) return { t: 'não é mais cobrada. A devolução foi pedida, e o Stripe ainda não respondeu', ruim: false };
  return { t: 'não é mais cobrada, e o dinheiro volta no mesmo cartão', ruim: false };
}
export const OLHAR: Record<NonNullable<Assinante['olhar']>, string> = {
  devolvida: 'Uma mensalidade foi devolvida no Stripe, e a cobrança continua todo mês.',
  parte: 'Uma parte do que ela pagou foi devolvida no Stripe, e a cobrança continua todo mês.',
  encerrada: 'O pagamento entrou depois de a clínica ser encerrada. A cobrança já parou, e o dinheiro está com a Silvea.',
};
/** Sobe, ou não, com o valor do contrato: subir pede 30 dias de aviso, descer vale já. */
export const sobe = (a: Assinante): boolean => a.valor_contrato > a.valor;
export const dizAumento = (a: Assinante): string => (a.aumento ? `Passa a ${reais(a.aumento.para)} na primeira cobrança a partir de ${diaCurto(a.aumento.em)}` : '');
export const dizPedida = (p: Pedida): string => `${reais(p.valor)} ${{ pedida: 'a caminho: a Silvea pede ao Stripe sozinha', feita: 'devolvidos. Aparece na fatura em alguns dias', recusada: 'não voltaram' }[p.situacao]}.`;
export const comoCobra = (a: Assinante): string => (a.como === 'cartao' ? `Cartão${a.final ? ` com final ${a.final}` : ''}` : '');
/** `Clínica, 2 pessoas a mais`. */
export const planoCom = (a: Pick<Assinante, 'plano' | 'a_mais'>): string => a.plano + (a.a_mais ? `, ${plural(a.a_mais, 'pessoa', 'pessoas')} a mais` : '');
/** O que muda sozinho na próxima cobrança, porque a clínica pediu. */
export const dizTroca = (a: Assinante): string => (a.troca ? `Em ${diaCurto(a.troca.em)} passa a ${planoCom(a.troca)}, por ${reais(a.troca.valor)}` : '');
export function estado(a: Assinante): { t: string; tom: string } {
  if (a.so_leitura) return { t: 'Só para leitura', tom: 'critico' };
  if (a.leitura_em) return { t: 'Marcada para leitura', tom: 'atencao' };
  if (a.situacao === 'atrasada') return { t: a.dias_atraso > 0 ? `Atrasada há ${plural(a.dias_atraso, 'dia', 'dias')}` : 'Não passou hoje', tom: a.pode_leitura ? 'critico' : 'atencao' };
  if (a.situacao === 'cancelada') return { t: a.atrasada_desde ? `Terminou em ${diaCurto(a.atrasada_desde)}` : 'Terminou', tom: 'atencao' };
  if (a.cancela_em) return { t: `Cancelou, vale até ${diaCurto(a.cancela_em)}`, tom: '' };
  if (a.situacao === 'marcada') return { t: 'Começa a pagar', tom: 'cor' };
  if (a.situacao === 'espera') return { t: 'Ainda não pagou', tom: '' };
  return { t: 'Em dia', tom: 'feito' };
}
/** A linha do alto: primeiro o que espera uma decisão. */
export function resumeAssinantes(l: Assinante[]): string {
  const n = (f: (a: Assinante) => boolean): number => l.filter(f).length;
  const decide = n((a) => a.pode_leitura && !a.leitura_em && !a.so_leitura), tarde = n((a) => a.situacao === 'atrasada'), velho = n(valorVelho);
  const mudo = n(semResposta), solto = n((a) => !!a.olhar || naoVoltou(a));
  const partes = [solto && plural(solto, 'com dinheiro para acertar', 'com dinheiro para acertar'), mudo && plural(mudo, 'sem resposta do Stripe', 'sem resposta do Stripe'), decide && plural(decide, 'já pode ir para leitura', 'já podem ir para leitura'), tarde && plural(tarde, 'atrasada', 'atrasadas'), velho && plural(velho, 'paga um valor antigo', 'pagam um valor antigo')].filter(Boolean);
  return partes.length ? `${partes.join(', ')}.` : 'Todas em dia.';
}
