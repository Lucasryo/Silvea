import { semAcento } from '../nucleo/texto';
import { leInstrucao as le, PRAZO, type Leitura as Lida } from './tomar';

export interface Leitura extends Lida {
  /** `7 dias`, quando a frase também diz uso contínuo: são dois prazos, e só quem receita sabe qual vale. */
  dois: string;
}
/** Em etapas ou com pausa, os dois prazos cabem na mesma frase: "por 7 dias, depois uso contínuo", "21 dias, pausa de 7". */
const ETAPAS = /\bdepois\b(?! d[aeo]s?\b)|\bem seguida\b|\bpausa|\bintervalo\b|\bciclos?\b/;
/** O que vem antes e diz que os dias não são até quando tomar: "a cada 3 dias", "retorno em 30 dias", "nos primeiros 7 dias", "receita válida por 6 meses", "caixa com 30 comprimidos para 30 dias". O servidor tem a mesma leitura, em `clinico/src/avisos.rs`: mudou uma, muda a outra. */
const ANTES = /\b(?:em|cada|apos|ha|daqui a|dentro de|primeir[oa]s|(?:valid\w+|vale)(?:\W+(?:por|de|para|ate))?|(?:caixas?|frascos?|cartelas?|embalage(?:m|ns)|quantidade|suficiente)(?:\W+(?:com|de)\W+\w+\W+\w+)?\W+para)\W*$/;
/** E o que vem depois: "5 dias por semana", "1 dia sim, 1 dia não". */
const DEPOIS = /^\s+(?:(?:por|na|da|ao|no|do)\s+(?:semana|mes)|sim)\b/;
const NAO = /^\s+nao\b/;
/** Os dias, com o que os liga à frase: sem isso, tirar o prazo deixaria "para" ou "por até" sozinho. */
const DIAS = new RegExp(`(?:\\b(?:por|durante|para)\\s+)?(?:\\bate\\s+)?(?<![\\p{L}\\d,])(${PRAZO})`, 'gu');
/** Onde estão, na frase, os dias e o uso contínuo, quando ela diz os dois ao mesmo tempo. */
export function doisPrazos(frase: string): { dias: [number, number]; sempre: [number, number]; fala: string } | null {
  const t = semAcento(frase);
  const s = /(?:\b(?:e|em|de)\s+)?(?:\buso\s+)?\bcontinuo\b/.exec(t);
  if (!s || ETAPAS.test(t)) return null;
  const alterna = /\bsim\b/.test(t);
  for (const d of t.matchAll(DIAS)) {
    const fim = d.index + d[0].length, numero = fim - d[1]!.length, resto = t.slice(fim);
    if (ANTES.test(t.slice(0, numero)) || DEPOIS.test(resto) || (alterna && NAO.test(resto))) continue;
    return { dias: [d.index, fim], sempre: [s.index, s.index + s[0].length], fala: frase.slice(numero, fim).toLowerCase() };
  }
  return null;
}
/** A frase lida por quem receita: com dois prazos ela não está completa, e nada se conta por ela. */
export function leInstrucao(frase: string): Leitura {
  const l = le(frase);
  const dois = doisPrazos(frase.normalize('NFC'))?.fala ?? '';
  return dois ? { ...l, dois, quantidade: 0, completa: false } : { ...l, dois };
}
