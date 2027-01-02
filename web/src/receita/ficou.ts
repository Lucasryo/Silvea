import { SvelteSet } from 'svelte/reactivity';
import { semAcento } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';
import type { NaoLi } from '../atendimento/le';
import type { Classe, Leitura, Porque } from './corta';

/** O que já está em receita desta consulta. `trecho`: o pedaço do texto de onde o item veio, quando veio dele. */
export interface NaReceita { nome: string; trecho?: string | undefined; /** O que o papel diz: o que ainda leva "digo" não escolheu qual vale. */ frase?: string | undefined }
/** O que o texto da consulta diz de remédio e não está na receita. `entendi`: foi lido inteiro, só não está nela. */
export interface Ficou {
  /** O pedaço, numa linha só, para mostrar. */ trecho: string; nome: string; como: string; entendi: boolean;
  /** O pedaço como está no texto: o item que nasce daqui e a resposta ficam presos a ele. */ frase?: string;
  porque?: Porque; /** As que cabem, cada uma com o que entra na receita. */ leituras?: Leitura[]; itens?: { nome: string }[];
}
type Dele = { nome: string; como: string; trecho: string };
interface Leu { itens: (Dele & { dito: string })[]; naoLi: NaoLi[] }
/** O que o servidor disse do texto salvo, com a lista inteira de marcas. */
export interface Trechos { faltam: { trecho: string; porque: Porque; itens: Dele[] }[]; fora: { trecho: string; classe: Classe; itens: Dele[] }[]; respondidos: string[] }

const base = (t: string): string => semAcento(t).split(/\s+\d|,/)[0]!.replace(/\s*\+\s*/g, ' com ').replace(/\bclav\b/, 'clavulanato').replace(/\bamoxi\b/, 'amoxicilina').replace(/\bacido clavulanico\b/, 'clavulanato').replace(/\s+/g, ' ').trim();
/** O mesmo remédio, com ou sem o tamanho e a forma: "vitamina D" e "vitamina B12" continuam dois. */
export const mesmoNome = (a: string, b: string): boolean => {
  const [x, y] = [base(a), base(b)];
  // Amoxicilina e amoxicilina com clavulanato são dois produtos.
  return Boolean(x && y) && x.includes(' com ') === y.includes(' com ') && (x === y || x.startsWith(`${y} `) || y.startsWith(`${x} `));
};
/** O que a pessoa mandou deixar de fora, ou tirou da receita. Vale enquanto o texto dela não muda, e só nesta tela aberta. */
const fora = new SvelteSet<string>();
const chave = (onde: Id, t: string): string => `${onde} ${semAcento(t).replace(/\s+/g, ' ').trim()}`;
export const deixaFora = (onde: Id, x: Pick<Ficou, 'trecho'>): void => void fora.add(chave(onde, x.trecho));
export const volta = (onde: Id, x: Pick<Ficou, 'trecho'>): void => void fora.delete(chave(onde, x.trecho));

const liso = (t: string): string => ` ${semAcento(t).split(/[^a-z0-9]+/).filter(Boolean).join(' ')} `;
/** O pedaço inteiro está dentro do outro, sem ligar para pontuação. */
const dentro = (um: string, outro: string): boolean => liso(um).length > 2 && liso(outro).includes(liso(um));
const CORRIGE = /\b(?:errata|corrigindo|correcao|digo|alias|retific\w+|ou melhor|na verdade)\b/;
/** Já há resposta: o pedaço está preso a um item, ou alguém escreveu o remédio à mão. A mesma conta de `cobre.rs`. */
function respondeu(x: Ficou, receita: NaReceita[], lidos: { nome: string; trecho: string }[]): boolean {
  const nomes = x.itens?.length ? x.itens.map((i) => i.nome) : x.entendi ? [x.nome] : [], t = x.frase ?? x.trecho;
  const aMao = (n: string): boolean => receita.some((r) => !r.trecho && mesmoNome(r.nome, n));
  if (x.porque === 'corrige') return nomes.some(aMao) || receita.some((r) => dentro(t, r.trecho ?? '') && !CORRIGE.test(semAcento(r.frase ?? '')));
  // A palavra que o corte não soube pôr só tem resposta quando o papel a diz, ou quando o item nasceu dela.
  if (!nomes.length && x.porque === 'nao_sei') return receita.some((r) => dentro(t, r.trecho ?? '') && (dentro(r.trecho ?? '', t) || liso(t).trim().split(' ').every((w) => liso(`${r.nome} ${r.frase ?? ''}`).includes(` ${w} `))));
  // O pedaço de um remédio só é dele mesmo com outro nome. Com dois dentro, cada um responde por si.
  const soEle = (r: NaReceita): boolean => lidos.filter((i) => dentro(i.trecho, r.trecho ?? '')).length < 2 || nomes.some((n) => mesmoNome(r.nome, n));
  if (receita.some((r) => dentro(t, r.trecho ?? '') && (!x.entendi || soEle(r)))) return true;
  return nomes.length > 0 && (x.porque === 'ou' ? nomes.some(aMao) : nomes.every(aMao));
}
/**
 * Nada some calado: o que foi lido e não está na receita, o que tem duas leituras e o que não foi entendido, na ordem do
 * texto. Quando o servidor já leu, vale o que ele pergunta, porque é ele quem segura a assinatura; a tela põe as leituras.
 */
export function ficouDeFora(l: Leu, s: Trechos | null, receita: NaReceita[], onde: Id): Ficou[] {
  const daqui: Ficou[] = [
    ...l.naoLi.map((x) => ({ ...x, entendi: false })),
    ...l.itens.map((x) => ({ trecho: x.dito, nome: x.nome, como: x.como, entendi: true, frase: x.trecho })),
  ];
  const igual = (a: string) => (x: Ficou): boolean => liso(x.frase ?? x.trecho) === liso(a);
  const tudo = s?.faltam.map((f): Ficou => {
    const li = daqui.find(igual(f.trecho)), i = f.itens[0], soEle = f.porque === 'nao_sei' && f.itens.length === 1;
    if (li && (li.entendi || !soEle)) return li;
    return { trecho: f.trecho.replace(/\s+/g, ' ').trim(), nome: i?.nome ?? li?.nome ?? '', como: i?.como ?? li?.como ?? '', entendi: soEle, frase: f.trecho, porque: f.porque, itens: f.itens };
  }) ?? daqui;
  const lidos = tudo.flatMap((x) => (x.entendi ? [{ nome: x.nome, trecho: x.frase ?? x.trecho }] : []));
  const falta = tudo.filter((x) => !respondeu(x, receita, lidos) && !fora.has(chave(onde, x.trecho)));
  // Dois remédios no mesmo pedaço são uma pergunta: pôs um na receita, o pedaço continua ali pelo outro.
  return falta.filter((x, n) => falta.findIndex((y) => y.trecho === x.trecho) === n);
}

/** O que aparece como dito, sem entrar na receita. */
export interface DeFora { trecho: string; diz: string; itens: Dele[] }
const DIZ: Partial<Record<Classe, string>> = { usa: 'já usa', parou: 'suspenso', nega: 'negado', outro: 'de outra pessoa', alergia: 'alergia', exame: 'exame', pensou: 'só pensado', cita: 'citado', conta: 'história', muda: 'mudou', cuidado: 'cuidado', assunto: 'não entrou' };
export const deFora = (l: { classe: Classe; trecho: string; itens: Dele[] }[], receita: NaReceita[]): DeFora[] =>
  l.flatMap((x) => (DIZ[x.classe] && !receita.some((r) => dentro(x.trecho, r.trecho ?? '')) ? [{ trecho: x.trecho.replace(/\s+/g, ' ').trim(), diz: DIZ[x.classe]!, itens: x.itens }] : []));

/** O que se tocou na tela de encerrar: a receita abre já com ele, na leitura escolhida. */
interface Levado { x: Ficou; l?: Leitura | undefined }
let espera: Levado | null = null;
export const levaParaReceita = (x: Ficou, l?: Leitura): void => void (espera = { x, l });
export function trouxe(): Levado | null {
  const x = espera;
  espera = null;
  return x;
}
