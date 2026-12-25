import { reais } from '../nucleo/dinheiro';
import { diaCurto, diaDaSemana, partes, SEMANA, somaDias } from '../nucleo/tempo';
import { primeiro } from '../nucleo/texto';
import type { Dia } from '../nucleo/tipos';
import type { Coluna, Guia, OrcamentoCurto, Quadro, Resposta, SituacaoGuia } from '../dinheiro/tipos';

export type Abre = 'ver' | 'resposta' | 'chance' | 'conta' | 'conversa';
/** O que acabou de acontecer com um orçamento e pede uma mão agora. */
export interface Vivo { id: string; aviso: string | null; o: OrcamentoCurto; t: string; s: string; r: Resposta | null }
export const COLUNAS: { v: Coluna; t: string; cor: string; vazio: string }[] = [
  { v: 'hoje', t: 'Chamar hoje', cor: 'var(--cor)', vazio: 'Ninguém para chamar hoje.' },
  { v: 'adiante', t: 'Mais adiante', cor: 'color-mix(in srgb, var(--cor) 48%, var(--papel))', vazio: 'Nada marcado para os próximos dias.' },
  { v: 'fecharam', t: 'Fecharam', cor: 'var(--feito)', vazio: 'Ninguém fechou nos últimos 30 dias.' },
  { v: 'recusaram', t: 'Não fecharam', cor: 'var(--tinta-3)', vazio: 'Ninguém disse não nos últimos 30 dias.' },
];
export const somaTudo = (q: Quadro): { n: number; valor: number } => Object.values(q.somas).reduce((s, x) => ({ n: s.n + x.n, valor: s.valor + x.valor }), { n: 0, valor: 0 });

const semana = (d: Dia): string => `${SEMANA[diaDaSemana(d)]}, ${diaCurto(d)}`;
/** Quando falar com a pessoa. Passou do dia, muda de tom e de frase, nunca só de cor. */
export function chamar(o: Pick<OrcamentoCurto, 'chamar_em'>, hoje: Dia): { t: string; tarde: boolean } {
  const d = o.chamar_em;
  if (!d) return { t: 'Sem dia para chamar', tarde: false };
  if (d < hoje) return { t: `Era para chamar ${semana(d)}`, tarde: true };
  return { t: d === hoje ? 'Chamar hoje' : d === somaDias(hoje, 1) ? 'Chamar amanhã' : `Chamar ${semana(d)}`, tarde: false };
}
/** O mesmo, no espaço do cartão e da tabela, onde a coluna já diz que é para chamar. */
export function quandoCurto(o: Pick<OrcamentoCurto, 'chamar_em'>, hoje: Dia): { t: string; tarde: boolean } {
  const d = o.chamar_em;
  const dia = d ? `${SEMANA[diaDaSemana(d)]!.slice(0, 3)}, ${diaCurto(d)}` : '';
  return !d ? { t: 'Sem dia para chamar', tarde: false } : d < hoje ? { t: `Era ${dia}`, tarde: true } : { t: d === hoje ? 'Hoje' : d === somaDias(hoje, 1) ? 'Amanhã' : dia[0]!.toUpperCase() + dia.slice(1), tarde: false };
}
export const respondeu = (o: Pick<OrcamentoCurto, 'respondido_em' | 'situacao'>, fuso: string, hoje: Dia): string =>
  o.respondido_em ? `${o.situacao === 'fechado' ? 'Fechou' : 'Respondeu'} ${((d) => (d === hoje ? 'hoje' : d === somaDias(hoje, -1) ? 'ontem' : semana(d)))(partes(o.respondido_em, fuso).dia)}` : '';

/** Três faixas de chance, com palavra junto da cor. */
export const faixa = (c: number): { t: string; tom: 'alta' | 'meia' | 'baixa' } =>
  c >= 60 ? { t: 'Boa chance', tom: 'alta' } : c >= 40 ? { t: 'Pode ir para os dois lados', tom: 'meia' } : { t: 'Está esfriando', tom: 'baixa' };

/** `Fisioterapia` vira `fisioterapia` no meio da frase, mas sigla fica como está. */
const miuda = (t: string): string => (/^[A-ZÀ-Ý][^A-ZÀ-Ý]/.test(t) ? t[0]!.toLowerCase() + t.slice(1) : t);

/** Sugestão de mensagem por regra. Não diz que vimos a pessoa abrir: isso é só para a equipe. */
export function conversa(o: OrcamentoCurto, clinica: string, hoje: Dia): string {
  const oi = `Oi, ${primeiro(o.paciente.nome)}! Aqui é da ${clinica}.`;
  const preco = `${reais(o.a_pagar)}${o.parcelas > 1 ? `, em até ${o.parcelas} vezes` : ''}`.replaceAll('\u00a0', ' ');
  const o_que = miuda(o.titulo);
  if (o.situacao === 'recusado') return `${oi} Ficamos de falar de novo sobre ${o_que}. Se ainda fizer sentido para você, refaço a conta e vemos juntos a melhor forma de pagar.`;
  const vale = o.valido_ate && o.valido_ate >= hoje && o.valido_ate <= somaDias(hoje, 7) ? ` Ele vale até ${diaCurto(o.valido_ate)}.` : '';
  return o.visto_vezes
    ? `${oi} Ficou alguma dúvida sobre o orçamento de ${o_que}? O valor é ${preco}.${vale} Se ajudar, vemos outra forma de pagar.`
    : `${oi} Mandei o orçamento de ${o_que} e queria saber se chegou bem. O valor é ${preco}.${vale} Posso explicar por aqui, se quiser.`;
}

export const GUIAS: { v: SituacaoGuia; t: string; cor: string; vazio: string }[] = [
  { v: 'pedida', t: 'Esperando o convênio', cor: 'color-mix(in srgb, var(--cor) 48%, var(--papel))', vazio: 'Nenhum pedido esperando.' },
  { v: 'autorizada', t: 'Autorizadas', cor: 'var(--cor)', vazio: 'Nenhuma guia para usar agora.' },
  { v: 'negada', t: 'Negadas', cor: 'var(--critico)', vazio: 'Nenhuma negada.' },
  { v: 'vencida', t: 'Vencidas', cor: 'var(--tinta-3)', vazio: 'Nenhuma vencida.' },
];
const dias = (de: Dia, ate: Dia): number => Math.round((Date.parse(ate) - Date.parse(de)) / 86_400_000);
const falta = (n: number): string => (n === 0 ? 'hoje' : n === 1 ? 'amanhã' : `em ${n} dias`);
/** O prazo que importa agora em cada guia. */
export function prazo(g: Guia, hoje: Dia): { t: string; tom: '' | 'atencao' | 'critico' } {
  if (g.situacao === 'pedida') return { t: g.dias === 0 ? 'Pedida hoje' : g.dias === 1 ? 'Sem resposta há 1 dia' : `Sem resposta há ${g.dias} dias`, tom: g.dias >= 7 ? 'atencao' : '' };
  if (g.situacao === 'negada') {
    if (!g.recurso_ate) return { t: 'Sem prazo de recurso anotado', tom: 'atencao' };
    const n = dias(hoje, g.recurso_ate);
    return n < 0 ? { t: `Prazo de recurso acabou em ${diaCurto(g.recurso_ate)}`, tom: 'critico' } : { t: `Recurso vence ${falta(n)}`, tom: n <= 7 ? 'critico' : 'atencao' };
  }
  if (!g.vence_em) return { t: 'Sem data para vencer', tom: '' };
  const n = dias(hoje, g.vence_em);
  return n < 0 ? { t: `Venceu em ${diaCurto(g.vence_em)}`, tom: 'critico' } : { t: `Vence ${falta(n)}`, tom: n <= 7 ? 'atencao' : '' };
}
/** Quem precisa de alguém primeiro: prazo perto de acabar, depois quem espera há mais tempo. */
export function urgencia(g: Guia, hoje: Dia): number {
  const p = prazo(g, hoje).tom;
  return (p === 'critico' ? 2000 : p === 'atencao' ? 1000 : 0) + (g.situacao === 'pedida' ? g.dias : 0);
}
