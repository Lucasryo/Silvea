import { SvelteSet } from 'svelte/reactivity';
import { semAcento } from '../nucleo/texto';
import { entre, PAL } from './doses';
import { PRAZO } from './tomar';

/**
 * Conta fechada: o que a frase de como tomar traz e ninguém leu. Número, medida ou palavra que muda a dose sem dono volta
 * aqui, com o pedaço da frase em volta, e o item não fica pronto até a pessoa reescrever ou confirmar.
 */
const MUDA_A_DOSE = 'dobr\\w+|dobro|triplo|metade|terco|quarto|alterna\\w*|intercal\\w+|aument\\w+|reduz\\w*|diminu\\w+|desmam\\w*|repet\\w+|ajust\\w+|exceto|pular|ataque|manutencao|conforme|se|caso|hgt|esquema|pomada|creme|colirio|xarope';
const SOLTO = new RegExp(`\\d[\\d.,/:-]*[a-z%]*(?:\\s?/\\s?[a-z]+\\b)*|(?<![a-z])(?:mg|mcg|kg|ui|meq|${entre(1.5, 999)}|mei[oa]|${MUDA_A_DOSE})(?![a-z])(?:\\s?/\\s?[a-z]+\\b)*`, 'g');
/** "Se não melhorar, volte", "se vomitar, avise": fala do que fazer, e não de quanto tomar. */
const DEPOIS_VOLTA = /\b(?:se|caso)\b[^,.;]*[,]?\s*(?:volt\w+|retorn\w+|procur\w+|avis\w+|lig\w+|suspend\w+|par(?:e|ar)\b)[^,.;]*|\b(?:volt\w+|retorn\w+|procur\w+|avis\w+|lig\w+|suspend\w+|par(?:e|ar))\b[^,.;]*?\b(?:se|caso)\b[^,.;]*|\bse (?:possivel|preferir)\b/g;
const VEZ = `(?:${PAL})\\s*(?:x|vez(?:es)?|dias?|doses?)`;
/** O ritmo que não é de todo dia: quem decide se é dia certo é `ritmo.ts`; aqui só se diz que o número tem dono. */
const RITMO: RegExp[] = [
  new RegExp(`${VEZ}\\s*(?:(?:por|na|a|ao|no|da|/)\\s*(?:semana|sem|mes)\\b|(?:semanais|semanal|mensais|mensal)\\b)`, 'g'),
  new RegExp(`\\b(?:de\\s+)?(${PAL})\\s*(?:em|/)\\s*(${PAL})\\s*(?:dias?|semanas?|mes(?:es)?)\\b`, 'g'),
  new RegExp(`\\b(?:de\\s+)?(48|72|36)\\s*(?:h|horas?)?\\s*(?:em|/)\\s*\\1\\s*(?:h|horas?)\\b|\\bcada\\s+(?:48|72|36)\\s*(?:h|horas?)\\b`, 'g'),
  new RegExp(`\\b(?:cada|intervalo de)\\s+(?:${PAL})\\s*(?:dias?|semanas?|mes(?:es)?)\\b`, 'g'),
  new RegExp(`(?:(?:${PAL})\\s*)?dias?\\s*(?:sim|nao)\\b`, 'g'),
  /\b[2-6]as?\b(?:[\s-]*feiras?)?/g, /\b(?:em )?(?:dias|semanas|noites|horarios) (?:alterna\w+|intercala\w+)|\b(?:alterna\w+|intercala\w+) (?:os |as )?(?:dias|semanas|lados?|narinas?)/g,
];
/** Caixa, validade e o número que já está nela. */
const EMBALAGEM: RegExp[] = [
  new RegExp(`\\b(?:(?:${PAL})\\s*)?(?:caixas?|frascos?|cartelas?|tubos?|bisnagas?|embalage(?:m|ns))\\b(?:\\s+(?:com|de)\\s+(?:${PAL})\\s*[a-z]+)?(?:\\s+para\\s+${PRAZO})?`, 'g'),
  new RegExp(`\\b(?:quantidade|suficiente)\\s+para\\s+${PRAZO}`, 'g'), new RegExp(`\\b(?:valid\\w+|vale)\\W+(?:por\\s+|de\\s+|para\\s+|ate\\s+)?${PRAZO}`, 'g'),
];
const TODO_PRAZO = new RegExp(`(?<![\\p{L}\\d,])${PRAZO}`, 'gu');

/** `resto` é a frase sem acento, com espaço no lugar do que já foi lido. `livre`: a dose muda no caminho, e vale a frase como está. */
export function sobra(escrito: string, resto: string, livre: boolean, prazos: [number, number][]): string[] {
  if (escrito.length !== resto.length) return [];
  let r = resto;
  const tira = (de: number, ate: number): void => void (r = r.slice(0, de) + ' '.repeat(ate - de) + r.slice(ate));
  for (const x of [DEPOIS_VOLTA, ...EMBALAGEM, ...RITMO]) for (const m of r.matchAll(x)) if (x !== RITMO[1] || m[1] === m[2]) tira(m.index, m.index + m[0].length);
  for (const [de, ate] of prazos) tira(de, ate);
  if (livre) {
    // O esquema é da pessoa e vai inteiro para o papel: a quantidade é a única conta que falta. Miligrama ali continua sem dono.
    for (const m of r.matchAll(TODO_PRAZO)) tira(m.index, m.index + m[0].length);
    for (const m of r.matchAll(new RegExp(`\\b(?:(?:reduz|aument|diminu|desmam|repet)\\w*|ataque|metade)\\b|(?<![\\d,./])(?:${PAL})(?:\\s+e\\s+mei[oa])?(?![\\d,./]|\\s*(?:mg|mcg|g|kg|%)\\b)(?:\\s*(?:comprimidos?|capsulas?|gotas?|jatos?|unidades?|ui|ml|doses?|ampolas?|vez(?:es)?|x)\\b)?`, 'g'))) tira(m.index, m.index + m[0].length);
  }
  const pedacos: [number, number][] = [];
  for (const m of r.matchAll(SOLTO)) {
    const ult = pedacos.at(-1), fim = m.index + m[0].replace(/[.,:/-]+$/, '').length;
    if (ult && /^[^,;.]{0,5}$/.test(r.slice(ult[1], m.index))) ult[1] = fim;
    else pedacos.push([m.index, fim]);
  }
  return pedacos.map(([de, ate]) => {
    // Uma palavra de cada lado, para a pessoa achar o pedaço na frase.
    const antes = /(?:[a-z]+\s+)?$/.exec(r.slice(0, de))![0].length, depois = /^(?:\s*[a-z]+)?/.exec(r.slice(ate))![0].length;
    return escrito.slice(de - antes, ate + depois).trim();
  });
}

/** As frases que a pessoa leu e mandou ficar como estão. Vale enquanto ela não muda uma letra, e só nesta tela aberta. */
const conferidas = new SvelteSet<string>();
const chave = (frase: string): string => semAcento(frase).replace(/\s+/g, ' ').trim();
export const ficaAssim = (frase: string): void => void conferidas.add(chave(frase));
export const jaConferida = (frase: string): boolean => conferidas.has(chave(frase));
