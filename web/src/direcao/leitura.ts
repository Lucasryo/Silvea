/** Como a direção lê os números. Só frases e desenho: nenhuma conta de dinheiro nasce aqui. */
import { nomeMes, somaMes } from '../dinheiro/mes';
import type { Atende, Direcao, Par } from '../dinheiro/tipos';
import { centoCheio } from '../nucleo/dinheiro';
import { plural, primeiro } from '../nucleo/texto';
import type { Centavos } from '../nucleo/tipos';

type Reais = (v: Centavos) => string;
/** `R$ 10.000 a mais`, `R$ 300 a menos`, `igual`. Sem nada antes, não há o que comparar. */
export const contra = (p: Par, reais: Reais): string => (!p.antes ? '' : p.valor === p.antes ? 'igual' : `${reais(Math.abs(p.valor - p.antes))} a ${p.valor > p.antes ? 'mais' : 'menos'}`);
/** Mês sem nenhum horário marcado é mês sem uso do sistema, não agenda vazia. */
export const temAntes = (a: Pick<Atende, 'antes'>): boolean => a.antes.abertas_min > 0 && a.antes.horarios > 0;
/** Ocupação que caiu dez pontos ou mais, com horas abertas nos dois meses. */
export const caiu = (a: Atende): boolean => a.abertas_min > 0 && temAntes(a) && a.antes.ocupacao - a.ocupacao >= 1000;
export const faltas = (h: { horarios: number; faltas: number }): number => (h.horarios ? Math.round((h.faltas * 10_000) / h.horarios) : 0);

/** `do Dr. Davi`, `da Dra. Marina`, `de Paula`. */
export const daPessoa = (n: string): string => (n.startsWith('Dr. ') ? `do ${n}` : n.startsWith('Dra. ') ? `da ${n}` : `de ${n}`);
const alta = (t: string): string => t[0]!.toUpperCase() + t.slice(1);
const NUMEROS = ['', 'um', 'dois', 'três', 'quatro', 'cinco'];
/** Uma frase que já diz se está tudo bem, e onde não está. A comparação é por dia aberto, nunca só o total. */
export function manchete(d: Direcao, reais: Reais): string {
  const [m, a] = [alta(nomeMes(d.mes)), nomeMes(somaMes(d.mes, -1))];
  if (!d.ate) return `${m} começa a contar amanhã`;
  const v = d.entrou.variacao;
  const cai = d.agenda.profissionais.filter(caiu);
  const porem = cai.length === 1 ? `, menos a agenda ${daPessoa(cai[0]!.curto)}` : cai.length ? ', mas a agenda esvaziou' : '';
  if (v === null) return d.acabou ? `${m} ${d.sobra.valor < 0 ? `ficou devendo ${reais(-d.sobra.valor)}` : `deixou ${reais(d.sobra.valor)}`}` : `${m} já tem ${reais(d.entrou.valor)}`;
  const verbo = d.acabou ? 'foi' : 'está';
  if (v >= 300) return `${m} ${verbo} melhor que ${a}${porem}`;
  if (v <= -300) return `${m} ${verbo} atrás de ${a}`;
  return `${m} ${verbo} no ritmo de ${a}${porem}`;
}
/** O porquê da frase, com a comparação honesta quando os dias abertos não são os mesmos. */
export function porque(d: Direcao, reais: Reais): string {
  if (!d.ate) return `Os números daqui vão até ontem, para o dia de hoje não atrapalhar a comparação.`;
  const a = nomeMes(somaMes(d.mes, -1));
  const inicio = `Entraram ${reais(d.entrou.valor)}${d.acabou ? '' : ' até ontem'}`;
  if (!d.entrou.antes) return `${inicio}. Não há ${a} para comparar.`;
  const { valor, antes } = d.dias_abertos;
  const dif = valor - antes;
  const n = Math.abs(dif);
  const ate = d.acabou ? '' : ' até o mesmo dia';
  const cada = d.entrou.variacao === null || Math.abs(d.entrou.variacao) < 100 ? 'está igual' : `são ${centoCheio(Math.abs(d.entrou.variacao))} a ${d.entrou.variacao > 0 ? 'mais' : 'menos'}`;
  const dias = dif ? `${alta(nomeMes(d.mes))} teve ${NUMEROS[n] ?? n} ${n === 1 ? 'dia aberto' : 'dias abertos'} a ${dif > 0 ? 'mais' : 'menos'}: por dia, ${cada}.` : `Os dois com ${plural(valor, 'dia aberto', 'dias abertos')}.`;
  return `${inicio}, ${d.entrou.valor === d.entrou.antes ? `igual a ${a}` : `${contra(d.entrou, reais)} que em ${a}`}${ate}. ${dias}`;
}

export type Acao = { nome: string; vai: string } | { nome: string; abre: 'meta' | 'parados' | 'agenda' };
export interface Decisao { id: string; titulo: string; texto: string; acao: Acao }
/** O que pede a pessoa, do mais urgente ao que pode esperar. Cada um diz por que está ali. */
export function decisoes(d: Direcao, pode: { meta: boolean }, reais: Reais): Decisao[] {
  const v: Decisao[] = [];
  const g = d.autorizacoes;
  const guias = '/orcamentos/autorizacoes';
  for (const x of g.mais_antigas.filter((y) => y.dias >= 7).slice(0, 2)) v.push({ id: x.id, titulo: `${primeiro(x.paciente)} espera o convênio há ${x.dias} dias`, texto: `${x.descricao}. O ${x.convenio} ainda não respondeu.`, acao: { nome: 'Ver a autorização', vai: guias } });
  if (g.negadas) v.push({ id: 'negadas', titulo: g.negadas === 1 ? 'Um convênio negou um pedido' : `Convênios negaram ${g.negadas} pedidos`, texto: 'O recurso tem prazo. Alguém precisa decidir se vale recorrer.', acao: { nome: 'Ver o que foi negado', vai: guias } });
  if (d.vai_entrar.atrasado) v.push({ id: 'atrasado', titulo: `${reais(d.vai_entrar.atrasado)} já deviam ter entrado`, texto: 'Venceram e ninguém confirmou. Pode ter caído e faltar só confirmar.', acao: { nome: 'Ver no caixa', vai: `/caixa?mes=${d.mes}&ver=a_entrar` } });
  if (d.orcamentos_parados.n) v.push({ id: 'parados', titulo: `${plural(d.orcamentos_parados.n, 'orçamento parado', 'orçamentos parados')}: ${reais(d.orcamentos_parados.valor)}`, texto: 'Enviados há mais de 15 dias, sem resposta.', acao: { nome: 'Ver os maiores', abre: 'parados' } });
  for (const a of d.agenda.profissionais.filter(caiu).slice(0, 2)) v.push({ id: `agenda-${a.id}`, titulo: `A agenda ${daPessoa(a.curto)} esvaziou`, texto: `Está em ${centoCheio(a.ocupacao)}, e em ${nomeMes(somaMes(d.mes, -1))} estava em ${centoCheio(a.antes.ocupacao)}.`, acao: { nome: 'Ver as horas', abre: 'agenda' } });
  if (g.vencendo) v.push({ id: 'vencendo', titulo: g.vencendo === 1 ? 'Uma autorização vence em até 7 dias' : `${g.vencendo} autorizações vencem em até 7 dias`, texto: 'Depois disso, é preciso pedir de novo ao convênio.', acao: { nome: 'Ver qual', vai: guias } });
  if (!d.acabou && pode.meta && !d.meta) v.push({ id: 'sem-meta', titulo: `${alta(nomeMes(d.mes))} está sem meta`, texto: 'Com uma meta, a previsão diz quanto falta.', acao: { nome: 'Definir a meta', abre: 'meta' } });
  if (!d.acabou && d.meta && d.meta.falta > 0) v.push({ id: 'meta', titulo: `Pela previsão, faltam ${reais(d.meta.falta)} para a meta`, texto: `A meta é sobrar ${reais(d.meta.valor)}, e a previsão é ${reais(d.previsao)}.`, acao: { nome: 'Ver o que muda isso', abre: 'meta' } });
  return v;
}

/** A escala dos quatro tubos é uma só: entra na esquerda, e o que sai come do que entrou. */
export function escala(d: Direcao): { teto: Centavos; de: (v: Centavos) => number } {
  const teto = Math.max(1, d.entrou.valor + d.vai_entrar.valor, d.entrou.antes, d.saiu.valor + d.vai_sair.valor, d.saiu.antes);
  return { teto, de: (v) => Math.max(0, Math.min(1, v / teto)) };
}
/** "E se": prévia da sobra do mês. As duas partes são porcentagens inteiras. */
export const eSe = (d: Direcao, entra: number, fecha: number): Centavos => d.previsao - Math.round((d.vai_entrar.valor * (100 - entra)) / 100) + Math.round((d.orcamentos_parados.valor * fecha) / 100);
export const media = (v: { entrou: Centavos }[]): Centavos => (v.length ? Math.round(v.reduce((s, x) => s + x.entrou, 0) / v.length) : 0);
export const melhor = <T extends { entrou: Centavos }>(v: T[]): T | null => v.reduce<T | null>((m, x) => (!m || x.entrou > m.entrou ? x : m), null);
