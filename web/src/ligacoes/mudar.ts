import { aparece, barrado, escolhido } from '../modulos/regra';
import { reais } from '../nucleo/dinheiro';
import { diaCheio } from '../nucleo/tempo';
import type { Centavos, Dia, Modulo } from '../nucleo/tipos';
import { aMais, comoPaga, leva, noDia, type Conta, type PlanoParaAssinar, type TrocaMarcada } from './assinatura';

/** Mudar de plano e comprar pessoas a mais. A conta em dinheiro é sempre do servidor: aqui só se decide o que perguntar e como dizer. */
export interface Escolha { plano: string; a_mais: number }
export interface ContaDaTroca {
  plano: { id: string; nome: string }; a_mais: number; ate: number | null; por_mes: Centavos; cheio: Centavos; desconto_ate: Dia | null;
  /** O que sai do cartão já. */ agora: Centavos; /** Nulo é na hora. */ quando: Dia | null; cobra_em: Dia | null; /** Volta igual ao confirmar. */ em: number;
}
/** O mesmo teto do servidor. */
const MAXIMO = 500;

const deHoje = (c: Conta): string | undefined => c.plano?.id ?? c.assinatura?.plano.id;
export const eDeHoje = (c: Conta, p: Pick<PlanoParaAssinar, 'id'>): boolean => p.id === deHoje(c);
/** Quantas pessoas o plano leva sem nenhuma a mais. No de hoje, `ate` já soma as que a clínica comprou. */
export const semAsMais = (c: Conta, p: PlanoParaAssinar): number | null => (eDeHoje(c, p) && c.a_mais ? c.a_mais.ate : p.ate);
export const vende = (c: Conta, p: PlanoParaAssinar): boolean => p.pessoa != null && semAsMais(c, p) !== null;
/** Até quantas pessoas a mais dá para ter no plano. Quem já comprou pode ficar com elas ou tirar, mesmo que ele não venda mais. */
export const maximo = (c: Conta, p: PlanoParaAssinar): number => (vende(c, p) ? MAXIMO : eDeHoje(c, p) ? (c.a_mais?.tem ?? 0) : 0);
/** Quantas pessoas a mais o plano pede para caber tanta gente. Nulo quando nem comprando cabe. */
export function precisa(c: Conta, p: PlanoParaAssinar, gente = c.pessoas): number | null {
  const falta = Math.max(0, gente - (semAsMais(c, p) ?? Infinity));
  return falta > maximo(c, p) ? null : falta;
}
/** O que a linha de cada plano diz: quantos leva, o que falta comprar, ou por que não cabe. */
export function dizPlano(c: Conta, p: PlanoParaAssinar): string {
  const base = semAsMais(c, p), falta = precisa(c, p);
  if (falta === null) return `Não cabe: a clínica tem ${c.pessoas} pessoas, e ele leva ${base === 1 ? 'uma' : `até ${base}`} e não vende pessoas a mais`;
  const hoje = eDeHoje(c, p);
  return `${leva({ ate: base })}${falta && !hoje ? `. Com ${aMais(falta)}, a equipe cabe` : ''}${hoje ? ', o de hoje' : ''}`;
}
export const aoEscolher = (c: Conta, p: PlanoParaAssinar): Escolha => ({ plano: p.id, a_mais: (eDeHoje(c, p) ? c.a_mais?.tem : precisa(c, p)) ?? 0 });
/** Por onde a janela começa. Quem veio porque a equipe não cabe já encontra lugar para mais uma pessoa. */
export function comeca(c: Conta, gente: boolean): Escolha | null {
  const hoje = c.planos.find((p) => eDeHoje(c, p));
  if (gente) {
    const n = c.pessoas + 1;
    const p = hoje && precisa(c, hoje, n) !== null ? hoje : c.planos.find((x) => x !== hoje && precisa(c, x, n) !== null);
    if (p) return { plano: p.id, a_mais: Math.max(precisa(c, p, n)!, p === hoje ? (c.a_mais?.tem ?? 0) : 0) };
  }
  const p = hoje ?? c.planos.find((x) => precisa(c, x) !== null);
  return p ? aoEscolher(c, p) : null;
}
export const nadaMuda = (c: Conta, e: Escolha): boolean => e.plano === deHoje(c) && e.a_mais === (c.a_mais?.tem ?? 0);
/** A rede caiu no meio da confirmação: a resposta do servidor diz se a troca valeu mesmo assim. */
export const valeu = (c: Conta, e: Escolha): boolean => nadaMuda(c, e) || (c.troca?.plano.id === e.plano && c.troca.a_mais === e.a_mais);

/** O que a clínica alcança hoje e o plano novo não leva, com o que está em uso na frente. Nulo é não saber, e a tela diz isso. */
export function perde(c: Conta, plano: string, modulos: Modulo[] | null): string[] | null {
  if (plano === deHoje(c)) return [];
  const novo = c.planos.find((p) => p.id === plano)?.fora;
  if (!novo || (novo.length && !modulos)) return null;
  // O que o plano de hoje já não leva foi dado à parte, e continua com a clínica.
  const antes = c.planos.find((p) => eDeHoje(c, p))?.fora ?? [];
  return (modulos ?? []).filter((m) => novo.includes(m.id) && !antes.includes(m.id) && aparece(m) && !barrado(m)).sort((a, b) => Number(escolhido(b)) - Number(escolhido(a))).map((m) => m.nome);
}

export const noBotao = (r: ContaDaTroca): string => (r.quando ? `Mudar em ${noDia(r.quando)}` : r.agora ? `Pagar ${reais(r.agora)} e mudar` : 'Mudar agora');
/** O que se lê antes do botão: quanto sai agora, quanto fica, quantos cabem e desde quando. */
export function linhasDa(r: ContaDaTroca, c: Conta): { t: string; v: string; s: string }[] {
  const cartao = c.assinatura && comoPaga(c.assinatura);
  const desconto = r.cheio > r.por_mes ? (r.desconto_ate ? `Com desconto até ${diaCheio(r.desconto_ate)}. Depois, ${reais(r.cheio)}.` : `Com o desconto de hoje. Sem ele, ${reais(r.cheio)}.`) : '';
  return [
    { t: 'Sai do cartão agora', v: r.agora ? reais(r.agora) : 'Nada', s: r.agora ? `Só a diferença dos dias até a próxima cobrança.${cartao ? ` ${cartao}.` : ''}` : '' },
    { t: 'Fica por mês', v: reais(r.por_mes), s: [r.cobra_em && `A próxima cobrança é em ${noDia(r.cobra_em)}.`, desconto].filter(Boolean).join(' ') },
    { t: 'Cabem', v: leva(r), s: r.a_mais ? `Já com ${aMais(r.a_mais)}.` : '' },
    { t: 'Vale', v: r.quando ? `A partir de ${noDia(r.quando)}` : 'Agora mesmo', s: r.quando ? 'Até lá, só o convite novo já segue o limite menor. Dá para desistir.' : r.agora ? 'Assim que o pagamento passar.' : '' },
  ];
}
/** A troca marcada, dita como o que vai acontecer. */
export function dizTroca(t: TrocaMarcada, c: Conta): { forte: string; resto: string } {
  const mesmo = t.plano.id === deHoje(c), com = t.a_mais ? `com ${aMais(t.a_mais)}` : 'sem pessoas a mais';
  return { forte: `Em ${noDia(t.em)}, o plano ${mesmo ? 'fica' : `passa a ser ${t.plano.nome}${t.a_mais ? ',' : ''}`}${mesmo || t.a_mais ? ` ${com}` : ''}.`, resto: `${reais(t.valor)} por mês. ${leva(t)}. Convite novo já segue o limite menor. O resto só muda no dia.` };
}

/** Erros depois dos quais não há o que escolher aqui: a tela relê como a clínica está. */
export const PARA = ['sem_assinatura', 'vai_acabar', 'atrasada', 'ja_marcada', 'conferindo', 'cobranca_desligada', 'clinica_suspensa'];

/** Espera a mão parar, pergunta uma vez, e só entrega a resposta da última pergunta. */
export function ultima<Q, R>(faz: (q: Q, sinal: AbortSignal) => Promise<R>, chega: (r: R) => void, falha: (e: unknown) => void, espera = 350): { pede: (q: Q, ja?: boolean) => void; larga: () => void } {
  let t: ReturnType<typeof setTimeout> | undefined;
  let vez: AbortController | undefined;
  const larga = (): void => {
    clearTimeout(t);
    vez?.abort();
    vez = undefined;
  };
  return {
    larga,
    pede(q, ja = false) {
      larga();
      const minha = (vez = new AbortController());
      const vai = (): void => void faz(q, minha.signal).then((r) => { if (vez === minha) chega(r); }, (e: unknown) => { if (vez === minha) falha(e); });
      if (ja) vai();
      else t = setTimeout(vai, espera);
    },
  };
}
