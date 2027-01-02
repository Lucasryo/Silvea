/** A frase que o papel leva em cada item. Quem monta é o servidor: a tela mostra a mesma, e não escreve outra. */
import { semAcento } from '../nucleo/texto';
import type { Id, ItemReceita, Medicamento, TipoMedicamento } from '../nucleo/tipos';

/** O remédio escolhido. Fora do catálogo não há `tipo`: quem diz é a pessoa, e só quando a Silvea não conhece o nome. */
export type Escolha = Pick<Medicamento, 'nome' | 'unidade'> & { id: Id | null; tipo?: TipoMedicamento | undefined; tipo_dito?: boolean | undefined };
type Dito = Pick<ItemReceita, 'instrucao' | 'jeito' | 'no_papel'>;

/** `nota` vai em linha própria: só existe quando a frase veio dos campos. */
export const noPapel = (i: Dito): { frase: string; nota: string } => (i.jeito === 'texto' ? { frase: i.instrucao, nota: '' } : i.jeito === 'campos' ? { frase: i.no_papel ?? '', nota: i.instrucao } : { frase: i.no_papel ?? i.instrucao, nota: '' });
export const fraseDe = (i: Dito): string => Object.values(noPapel(i)).filter(Boolean).join(' ');

/** A apresentação que veio do catálogo e que o nome não diz: aparece onde se confere, para ninguém assinar sem ver. */
export const formaDe = (i: Pick<ItemReceita, 'nome' | 'unidade' | 'medicamento_id'>): string => (i.medicamento_id && i.unidade && !semAcento(i.nome).includes(semAcento(i.unidade)) ? i.unidade : '');
export const comForma = (i: Pick<ItemReceita, 'nome' | 'unidade' | 'medicamento_id'>): string => [i.nome, formaDe(i)].filter(Boolean).join(', ');

const SEM_NADA = { dose: null, vezes: null, se_precisar: false, dias: null, continuo: false, quantidade: null };
/** O remédio e o que a pessoa escreveu de como tomar. Sem nada escrito, ela vai tocar nos campos. `trecho`: a frase da consulta de onde veio. */
export const itemDe = (m: Escolha, como = '', trecho = ''): ItemReceita => ({
  medicamento_id: m.id, nome: m.nome, unidade: m.unidade, ...(m.tipo && { tipo: m.tipo }), ...(m.tipo && m.tipo_dito && !m.id && { tipo_dito: true }),
  ...SEM_NADA, jeito: como ? 'texto' : 'campos', instrucao: como, ...(trecho && { trecho }),
});
/** O mesmo item, em outra receita. Não fica preso à consulta de onde saiu, e a de antes leva a frase que o papel dela levou. */
export function deNovo(i: ItemReceita): ItemReceita {
  const { trecho: _t, no_papel, folha: _f, lista: _l, talonario: _n, falta_tipo: _q, ...x } = i;
  return x.jeito ? x : { ...x, ...SEM_NADA, quantidade: x.quantidade, jeito: 'texto', instrucao: no_papel ?? x.instrucao };
}

/** Só o que vai para o servidor. A folha e a frase do papel, é ele quem diz. */
export const limpo = ({ folha: _f, lista: _l, falta_tipo: _q, no_papel: _p, ...i }: ItemReceita): ItemReceita => i;

/** O que a consulta diz hoje de um remédio que já está na receita. */
export interface Agora { nome: string; como: string; trecho: string }
const numeros = (t: string): string => (semAcento(t).match(/\d[\d.,]*/g) ?? []).join(' ');
const corrido = (t: string): string => semAcento(t).replace(/[\s.,;]+/g, ' ').trim();
/** A frase em volta mudou, mas o remédio, a força e o jeito de tomar são os mesmos: não há o que escolher. */
export const mesmaFrase = (i: Dito & { nome: string }, a: Agora): boolean => numeros(i.nome) === numeros(a.nome) && corrido(fraseDe(i)) === corrido(a.como);

/** Em que hora do dia cada remédio entra. Só o que a frase diz: intervalo de horas a tela não traduz em relógio. */
export const MOMENTOS = ['Ao acordar', 'No almoço', 'À tarde', 'No jantar', 'À noite', 'Ao longo do dia', 'Só se precisar'] as const;
export function momentos(i: Dito & Pick<ItemReceita, 'se_precisar' | 'vezes'>): number[] {
  const t = semAcento(fraseDe(i));
  if (i.se_precisar || /\bse (?:precis|necess|dor\b|febr|houver|tiver|sentir)|\bem caso\b|\bquando (?:precis|tiver|doer)/.test(t)) return [6];
  if (/\d+ ?h?\w* (?:em|\/) ?\d+|\d ?\/ ?\d+ ?h|a cada \d+/.test(t)) return [5];
  // "Não tomar à noite" fala de um lugar onde o remédio não entra.
  const sim = t.split(/[.,;]/).filter((x) => !/\b(nao|nunca|evit\w*|sem)\b/.test(x)).join('.');
  const r = [/\bmanha|jejum|acordar|\b(?:no|do|o) cafe\b/, /almoco|meio.dia/, /(?:a|de|pela) tarde/, /jantar/, /(?:a|de|pela) noite|e noite|deitar|dormir/].flatMap((x, k) => (x.test(sim) ? [k] : []));
  // "Três vezes ao dia, uma de manhã": a frase pede mais do que os lugares que ela diz.
  return r.length && (i.vezes ? i.vezes <= r.length : !/\b(?:[2-9]|duas|tres|quatro) ?(?:x|vezes)/.test(t)) ? r : [5];
}
