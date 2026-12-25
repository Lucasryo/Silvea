import { semAcento } from '../../nucleo/texto';
import type { Achado } from '../../atendimento/evolucao';
import type { Dia } from '../../nucleo/tipos';
import type { Calculo, CampoDaConta, Falta, Usou, ValorDaConta } from './tipos';

/** O que o texto diz e uma conta pode usar: o número, onde ele está e quais contas ele chama. */
export interface Dito { campo: string | null; valor: number | string | null; de: number; ate: number; chama: string[] }

const V = '(?:\\s*(?:de|:|=|em|foi|deu|e|atual|hoje|serica|plasmatica|esta em))*\\s*';
const D = '(\\d{1,4}(?:[.,]\\d{1,3})?)';
/** Número de outra pessoa, de outro dia ou o quanto mudou não é o número de agora. */
const DE_OUTRO = /\b(mae|pai|irmao|irma|filho|filha|esposa|marido|tutora?|bebe|feto|ideal|seco|meta|nascer|nasceu)\b/;
const DE_ANTES = /^\s*(?:kg|quilos?|cm|m\b|mg\/dl)?\s*(?:,\s*)?(?:a menos|a mais|em (?:jan|fev|mar|abr|mai|jun|jul|ago|set|out|nov|dez|\d)|de \d{1,2}\/|ha \d|no (?:mes|ano) passado|na (?:ultima|outra))/;
/** Escrever "peso 72" não pede a conta em voz alta: ela aparece porque o número mudou. O nome da conta pede. */
const NOMES: [RegExp, string[]][] = [
  [/\b(?:imc|indice de massa corporal)\b/, ['imc']],
  [/\b(?:filtracao glomerular|filtracao do rim|tfg|rfg|clearance|ckd-?epi|funcao renal)\b/, ['filtracao']],
  [/\b(?:depuracao|cockcroft)\b/, ['depuracao']],
  [/\bsuperficie corporal\b/, ['superficie', 'superficie_animal']],
  [/\bidade gestacional\b/, ['gestacao']],
  [/\b(?:gasto energetico|necessidade de energia|energia em repouso)\b/, ['gasto_crianca', 'repouso_animal']],
  [/\bcaminhada de (?:6|seis) minutos\b/, ['caminhada']],
  [/\bfrequencia (?:de treino|alvo)\b/, ['frequencia']],
];

export type Nota = Achado & { sub: string; feito: boolean };

/** Nome que cabe numa linha da margem. */
const CURTO: Record<string, string> = { depuracao: 'Depuração', gasto_crianca: 'Energia do dia', caminhada: 'Caminhada', frequencia: 'Batimentos' };

const num = (t: string): number => Number(t.replace(',', '.'));

/** "10/08" sem ano é o último 10 de agosto que já passou. */
function diaDe(d: string, m: string, a: string | undefined, hoje: Dia): Dia | null {
  const p = (n: number): string => String(n).padStart(2, '0');
  const dia = (ano: number): Dia => `${ano}-${p(+m)}-${p(+d)}` as Dia;
  const ano = a ? (a.length === 2 ? 2000 + +a : +a) : dia(+hoje.slice(0, 4)) > hoje ? +hoje.slice(0, 4) - 1 : +hoje.slice(0, 4);
  const x = dia(ano), q = new Date(`${x}T12:00:00Z`);
  return !Number.isNaN(q.getTime()) && q.toISOString().slice(0, 10) === x ? x : null;
}

/** Lê os números que a evolução já diz. Só o que está colado no nome: na dúvida, não lê. */
export function ditos(t: string, hoje: Dia): Dito[] {
  const l: Dito[] = [];
  // Só a quebra de linha separa: o ponto pode ser a vírgula de 1.4.
  for (const f of t.matchAll(/[^\n;]+/g)) {
    const b = semAcento(f[0]);
    if (b.length !== f[0].length) continue;
    const poe = (m: RegExpExecArray, campo: string | null, valor: Dito['valor'], chama: string[]): void => {
      if (campo && l.some((x) => x.campo === campo)) return;
      const de = f.index + m.index;
      l.push({ campo, valor, de, ate: de + m[0].trimEnd().length, chama });
    };
    const livre = (m: RegExpExecArray): boolean => !DE_OUTRO.test(b.slice(Math.max(0, m.index - 40), m.index + m[0].length)) && !DE_ANTES.test(b.slice(m.index + m[0].length));
    let m: RegExpExecArray | null;
    if ((m = new RegExp(`\\b(?:creatinina|creat|cr)\\b${V}${D}(?:\\s*mg/dl)?`).exec(b)) && livre(m) && !/^\s*(?:u?mol|µmol|g\b|mg)/.test(b.slice(m.index + m[0].length))) poe(m, 'creatinina', num(m[1]!), ['filtracao']);
    if ((m = new RegExp(`\\b(?:peso|pesa|pesou|pesando)\\b${V}${D}\\s*(?:kg|quilos)\\b`).exec(b) ?? new RegExp(`\\b(?:peso|pesa|pesou|pesando)\\b${V}${D}(?![\\d/%]|\\s*(?:g|gramas)\\b)`).exec(b)) && livre(m)) poe(m, 'peso', num(m[1]!), ['imc']);
    if ((m = new RegExp(`\\b(?:altura|estatura|mede|medindo)\\b${V}(\\d{2,3}(?:[.,]\\d)?\\s*cm|[012][.,]\\d{1,2}\\s*m?)\\b`).exec(b)) && livre(m)) poe(m, 'altura', num(m[1]!.replace(/\s*c?m$/, '')) * (/cm$/.test(m[1]!) || num(m[1]!.replace(/\s*c?m$/, '')) > 3 ? 1 : 100), ['imc']);
    if ((m = /\b(?:dum|ultima menstruacao)\b\D{0,12}(\d{1,2})\/(\d{1,2})(?:\/(\d{4}|\d{2}))?(?!\d)/.exec(b)) && livre(m)) {
      const d = diaDe(m[1]!, m[2]!, m[3], hoje);
      if (d) poe(m, 'dum', d, ['gestacao']);
    }
    if ((m = /\b(?:andou|caminhou|percorreu|caminhada de (?:6|seis) minutos)\b\D{0,12}(\d{2,4})\s*(?:m|metros)\b/.exec(b)) && livre(m)) poe(m, 'distancia', num(m[1]!), ['caminhada']);
    for (const [re, chama] of NOMES) if ((m = re.exec(b))) poe(m, null, null, chama);
  }
  for (const x of l) if (typeof x.valor === 'number') x.valor = Math.round(x.valor * 1000) / 1000;
  return l.sort((a, b) => a.de - b.de);
}
export const valoresDitos = (l: Dito[]): Record<string, ValorDaConta> => Object.fromEntries(l.filter((x) => x.campo).map((x) => [x.campo!, x.valor]));

/** O número do texto que perdeu para o que a pessoa corrigiu e guardou na ficha. */
export type Vencidos = Record<string, { dito: ValorDaConta; guardado: ValorDaConta }>;
/** O que se guardou agora vence o que o texto dizia. A gestação que terminou vence a data dela: nulo é "não vale mais". */
export function vence(texto: Record<string, ValorDaConta>, guardou: Record<string, number | string>): Vencidos {
  const r: Vencidos = {};
  for (const [k, v] of Object.entries(guardou)) if (k in texto && texto[k] !== v) r[k] = { dito: texto[k]!, guardado: v };
  if ('terminou' in guardou && 'dum' in texto) r.dum = { dito: texto.dum!, guardado: null };
  return r;
}
/** Enquanto o texto disser o mesmo número antigo, vale a ficha. Escreveu outro, vale o texto. */
export const semVencidos = (d: Record<string, ValorDaConta>, v: Vencidos): Record<string, ValorDaConta> => Object.fromEntries(Object.entries(d).filter(([k, x]) => !(k in v) || v[k]!.dito !== x));
/** Desfez a correção, a ficha não tem mais aquele número: o texto volta a valer. */
export function aindaVencidos(v: Vencidos, contas: Calculo[], trocas: Record<string, ValorDaConta>): Vencidos {
  const na = new Map(contas.flatMap((c) => c.usou).map((x) => [x.id, x.valor]));
  const fica = Object.entries(v).filter(([k, x]) => x.guardado === null || k in trocas || na.get(k) === x.guardado);
  return fica.length === Object.keys(v).length ? v : Object.fromEntries(fica);
}

export const quer = (c: Calculo): Falta[] => c.falta.filter((x) => !x.opcional);
const e = (l: string[]): string => (l.length > 1 ? `${l.slice(0, -1).join(', ')} e ${l.at(-1)}` : (l[0] ?? ''));
export const oQueFalta = (c: Calculo): string => `Falta ${e(quer(c).map((x) => x.nome.toLowerCase()))}`;
export const escrito = (c: Calculo): string => (c.resultado ? [c.resultado.texto, c.resultado.unidade].filter(Boolean).join(' ') : '');

/**
 * A conta pronta, ao lado da frase que a chamou. A que falta número só aparece quando a pessoa disse o nome dela ou
 * a creatinina: peso sozinho não vira cobrança de altura. Feita é a que já está escrita com estes números.
 */
export function naMargemAsContas(l: Dito[], contas: Calculo[], texto = ''): Nota[] {
  const r: Nota[] = [];
  for (const d of l) {
    const c = d.chama.map((id) => contas.find((x) => x.id === id)).find((x) => x && !x.nao_vale);
    if (!c || r.some((x) => x.chave === `conta:${c.id}`)) continue;
    const pediu = !d.campo || d.campo === 'creatinina';
    if (!c.resultado && !(pediu && quer(c).length)) continue;
    r.push({ chave: `conta:${c.id}`, tipo: 'conta', de: d.de, ate: d.ate, titulo: CURTO[c.id] ?? c.nome, texto: c.id, sub: c.resultado ? escrito(c) : oQueFalta(c), feito: Boolean(c.frase && texto.includes(c.frase)) });
  }
  return r;
}
/** Duas notas não dividem a mesma palavra: a que já estava fica. */
export function semBriga<T extends { de: number; ate: number }>(a: T[], b: T[]): T[] {
  return [...a, ...b.filter((x) => !a.some((y) => x.de < y.ate && y.de < x.ate))].sort((x, y) => x.de - y.de);
}

/** Os números de todas as contas, sem repetir: é a mesa onde se troca um e todas andam. */
export function mesa(contas: Calculo[]): (Usou | Falta)[] {
  const r = new Map<string, Usou | Falta>();
  for (const c of contas) {
    if (c.nao_vale) continue;
    for (const x of c.usou) if (!r.has(x.id) || !('valor' in r.get(x.id)!)) r.set(x.id, x);
    for (const x of c.falta) if (!r.has(x.id)) r.set(x.id, x);
  }
  const ordem = ['idade', 'sexo', 'peso', 'altura', 'creatinina', 'distancia', 'dum', 'us_dia', 'us_semanas', 'us_dias', 'base'];
  return [...r.values()].sort((a, b) => ordem.indexOf(a.id) - ordem.indexOf(b.id));
}
export const temValor = (x: Usou | Falta): x is Usou => 'valor' in x;

/** De onde veio o número, em duas palavras. */
export function origem(x: Usou, noTexto: boolean): string {
  if (x.de === 'agora') return x.id === 'base' ? 'Escolha' : noTexto ? 'Do texto' : 'Digitado agora';
  const em = x.velho ?? (x.em ? `${x.em.slice(8)}/${x.em.slice(5, 7)}/${x.em.slice(2, 4)}` : '');
  return x.de === 'cadastro' ? (x.em ? `Em ${em}` : 'Do cadastro') : `${x.de === 'exame' ? 'Exame' : 'Ficha'}, ${em}`;
}
/** O que cada data e número vale na ficha. Só o que foi digitado agora e tem onde morar. */
export function paraGuardar(contas: Calculo[]): Map<string, Record<string, number | string>> {
  const r = new Map<string, Record<string, number | string>>();
  for (const x of mesa(contas)) if (temValor(x) && x.de === 'agora' && x.ficha) r.set(x.ficha, { ...r.get(x.ficha), [x.id]: x.valor });
  // Semanas sem o dia do ultrassom não dizem nada depois.
  const g = r.get('gestacao');
  if (g && !g.dum && !(g.us_dia && g.us_semanas !== undefined)) r.delete('gestacao');
  return r;
}
export const OPCOES: Record<'sexo' | 'base', { v: string; t: string }[]> = {
  sexo: [{ v: 'feminino', t: 'Mulher' }, { v: 'masculino', t: 'Homem' }],
  base: [{ v: 'dum', t: 'Menstruação' }, { v: 'us', t: 'Ultrassom' }],
};
/** O campo como se digita: vírgula, e a data como o navegador quer. */
export const paraDigitar = (x: CampoDaConta & { valor?: number | string }): string => (x.valor === undefined ? '' : typeof x.valor === 'number' ? String(x.valor).replace('.', ',') : x.valor);
