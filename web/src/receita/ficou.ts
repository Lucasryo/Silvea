import { SvelteSet } from 'svelte/reactivity';
import { semAcento } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';

/** O que o texto da consulta diz de remédio e não está na receita. `entendi`: foi lido inteiro, só não está nela. */
export interface Ficou { trecho: string; nome: string; como: string; entendi: boolean; /** A frase inteira: o item que nasce daqui fica preso a ela. */ frase?: string }
interface Leu { itens: { nome: string; como: string; dito: string; trecho: string }[]; duvida: string[]; naoLi: { trecho: string; nome: string; como: string; frase: string }[] }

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

/** Nada some calado: o que foi lido e saiu, o que ficou em dúvida e o que não foi entendido, na ordem do texto. */
export function ficouDeFora(l: Leu, nomes: string[], onde: Id): Ficou[] {
  const tem = (nome: string): boolean => Boolean(nome) && nomes.some((n) => mesmoNome(n, nome));
  return [
    ...l.naoLi.map((x) => ({ ...x, entendi: false })),
    ...l.duvida.map((nome) => ({ trecho: nome, nome, como: '', entendi: false })),
    ...l.itens.map((x) => ({ trecho: x.dito, nome: x.nome, como: x.como, entendi: true, frase: x.trecho })),
  ].filter((x) => !tem(x.nome) && !fora.has(chave(onde, x.trecho)));
}

/** O remédio que o servidor achou no texto pela lista inteira de marcas, e a tela não conhecia. O que ela já leu, ela já mostra. */
export const achouMais = (l: Leu, citados: { nome: string; trecho: string }[], nomes: string[], onde: Id): Ficou[] => {
  const leu = [...l.itens.map((x) => x.nome), ...l.duvida, ...l.naoLi.map((x) => x.nome)];
  return citados.filter((c) => ![...leu, ...nomes].some((n) => mesmoNome(n, c.nome)) && !l.naoLi.some((x) => ditoEm(x.trecho, c.nome)) && !fora.has(chave(onde, c.trecho)))
    .map((c) => ({ ...c, como: '', entendi: true }));
};
/** O nome está escrito neste trecho? */
export const ditoEm = (trecho: string, nome: string): boolean => semAcento(trecho).includes(semAcento(nome));

/** O trecho tocado na tela de encerrar: a receita abre já com ele. */
let espera: Ficou | null = null;
export const levaParaReceita = (x: Ficou): void => void (espera = x);
export function trouxe(): Ficou | null {
  const x = espera;
  espera = null;
  return x;
}
