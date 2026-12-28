import { reais } from '../nucleo/dinheiro';
import { duracao } from '../nucleo/tempo';
import { semAcento } from '../nucleo/texto';
import type { Centavos, Id, Profissional, TipoAtendimento } from '../nucleo/tipos';

/** Um serviço com uma pessoa que o faz. Sem pessoa escolhida, vale o tempo do próprio serviço. */
export interface Opcao { tipo: Id; prof: Id | ''; nome: string; area: string; curto: string; dur: number }
export interface Grupo { area: string; itens: Opcao[] }
/** O que o servidor conta de um serviço para quem paga: o preço, e o de cada pessoa que tem o seu. */
export interface DoServico { tipo_id: Id; /** O mesmo serviço na tabela de preços, quando os dois estão ligados. */ procedimento_id?: Id | null; preco: Centavos | null; /** O convênio não paga este serviço. */ nao_paga: boolean; /** Valor combinado com o convênio, e não o da tabela. */ combinado: boolean; pessoas: Record<Id, Centavos> }
export interface Precos { convenio: string | null; itens: DoServico[] }

/** Até aqui os serviços cabem à vista, cada um no seu botão. Passou, a pessoa escreve e acha. */
export const CABEM = 6;

export const opcoes = (profs: Profissional[], tipos: TipoAtendimento[]): Opcao[] =>
  tipos.flatMap((t) => profs.flatMap((p) => {
    const x = p.tipos.find((y) => y.id === t.id);
    return x ? [{ tipo: t.id, prof: p.id, nome: t.nome, area: t.especialidade ?? '', curto: p.curto, dur: x.duracao_min }] : [];
  }));

/** Cada serviço uma vez só, na ordem da clínica. */
export const semRepetir = (v: Opcao[]): Opcao[] => v.filter((o, i) => v.findIndex((x) => x.tipo === o.tipo) === i);

const casa = (o: Opcao, palavras: string[]): boolean => {
  const t = semAcento(`${o.nome} ${o.area} ${o.curto}`);
  return palavras.every((p) => t.includes(p));
};
/**
 * O que a pessoa escreveu, em qualquer ordem: serviço, especialidade ou quem faz. Vazio, só os da pessoa escolhida.
 * Escrito, procura em todo mundo, com a pessoa escolhida na frente.
 */
export function acha(v: Opcao[], texto: string, prof: Id | ''): Opcao[] {
  const palavras = semAcento(texto).split(/\s+/).filter(Boolean);
  if (!palavras.length) return prof ? v.filter((o) => o.prof === prof) : semRepetir(v);
  const r = v.filter((o) => casa(o, palavras));
  return [...r.filter((o) => o.prof === prof), ...r.filter((o) => o.prof !== prof)].slice(0, 40);
}
/** Junto por especialidade, na ordem em que aparecem. O que é de todo mundo, como consulta e retorno, vem antes: é o que mais se marca. */
export function agrupa(v: Opcao[]): Grupo[] {
  const m = new Map<string, Opcao[]>();
  for (const o of v) m.set(o.area, [...(m.get(o.area) ?? []), o]);
  return [...m].map(([area, itens]) => ({ area, itens })).sort((a, b) => Number(Boolean(a.area)) - Number(Boolean(b.area)));
}

export const doServico = (p: Precos | null | undefined, tipo: Id): DoServico | undefined => p?.itens.find((x) => x.tipo_id === tipo);
/** O preço com esta pessoa. Nulo é que a clínica não disse quanto custa, e nunca que é de graça. */
export const valor = (d: DoServico | undefined, prof: Id | ''): Centavos | null => (d ? ((prof && d.pessoas[prof]) || d.preco) : null);

/** `R$ 350`, `sem custo`, `o convênio não paga`. Vazio quando não há o que dizer. */
export function dizPreco(p: Precos | null | undefined, tipo: Id, prof: Id | ''): string {
  const d = doServico(p, tipo);
  if (!p || !d) return '';
  if (d.nao_paga) return 'o convênio não paga';
  // Sem pessoa escolhida e cada uma com o seu, o preço é uma faixa.
  const outros = prof ? [] : Object.values(d.pessoas);
  const v = valor(d, prof);
  if (v === null && !outros.length) return p.convenio ? 'sem preço combinado' : '';
  const todos = [...(v === null ? [] : [v]), ...outros];
  const menor = Math.min(...todos);
  return menor === Math.max(...todos) ? (menor ? reais(menor) : 'sem custo') : `a partir de ${reais(menor)}`;
}
export const dizTudo = (o: { tipo: Id; prof: Id | ''; dur: number }, p: Precos | null | undefined): string => [duracao(o.dur), dizPreco(p, o.tipo, o.prof)].filter(Boolean).join(', ');

/** O serviço de quem vem pela primeira vez: "Primeira conversa", "Primeira consulta", "Avaliação". Reavaliação não é. */
export const ehPrimeira = (nome: string): boolean => /\bprimeir[oa]\b|^avaliacao( inicial)?$/.test(semAcento(nome).trim());
type Feito = Pick<TipoAtendimento, 'id' | 'nome' | 'especialidade'>;
/**
 * O que vem depois do primeiro com a mesma pessoa, só quando o nome diz: "Sessão", "Retorno". Aplicação e limpeza são
 * escolha de gente, porque o preço é outro. De outra especialidade também não: sem nenhum, nada.
 */
export function depoisDaPrimeira<T extends Feito>(faz: T[], primeira: Id): T | undefined {
  const area = faz.find((t) => t.id === primeira)?.especialidade ?? null;
  const segue = faz.filter((t) => /^(sessao|retorno)\b/.test(semAcento(t.nome).trim()));
  return segue.find((t) => (t.especialidade ?? null) === area) ?? segue.find((t) => !t.especialidade);
}
/** O serviço que já vem marcado quando ninguém escolheu: o primeiro da lista, ou o que segue, para quem já teve a primeira vez. */
export function tipoDeSaida(faz: Feito[], quem: { ultima_visita: unknown; proximos: { tipo_id: Id }[] } | undefined): Id | '' {
  const primeiro = faz[0];
  if (!primeiro) return '';
  if (!ehPrimeira(primeiro.nome)) return primeiro.id;
  const ja = Boolean(quem && (quem.ultima_visita || quem.proximos.some((p) => faz.some((t) => t.id === p.tipo_id && ehPrimeira(t.nome)))));
  return (ja && depoisDaPrimeira(faz, primeiro.id)?.id) || primeiro.id;
}

/** Quem paga este horário, por extenso: nada escolhido vale a ficha. É o que vai para o servidor. */
export type Paga = { convenio_id: Id | null; particular: boolean };
export interface DaFicha { id: Id | null; nome: string }
/** O que a pessoa escolheu contra o que já está na ficha. Igual à ficha, não manda nada: a ficha mudando, o horário acompanha. */
export function paga(quer: Id | null | undefined, ficha: DaFicha | null | undefined): Partial<Paga> {
  if (quer === undefined || (ficha !== undefined && quer === (ficha?.id ?? null) && !(ficha && !ficha.id))) return {};
  return quer ? { convenio_id: quer } : { particular: true };
}
