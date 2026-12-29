import { semAcento } from '../nucleo/texto';
import { temDiasCertos } from './ritmo';
import { PAL } from './doses';
import { emDias, leInstrucao as le, PRAZO, type Leitura as Lida } from './tomar';

export interface Leitura extends Lida {
  /** `7 dias`, quando a frase também diz uso contínuo: são dois prazos, e só quem receita sabe qual vale. */
  dois: string;
}
/** Em etapas ou com pausa, os dois prazos cabem na mesma frase: "por 7 dias, depois uso contínuo", "21 dias, pausa de 7". */
const ETAPAS = /\bdepois\b(?! d[aeo]s?\b)|\bem seguida\b|\bpausa|\bintervalo\b|\bciclos?\b/;
/** "Caixa para 30 dias", "caixa com 30 comprimidos para 30 dias": para quanto tempo é a quantidade. */
const CAIXA = `(?:caixas?|frascos?|cartelas?|embalage(?:m|ns)|quantidade|suficiente)(?:\\W+(?:com|de)\\W+(?:${PAL}|\\w+)\\W+\\w+)?\\W+para`;
const RENDE = new RegExp(`\\b${CAIXA}\\W*$`);
/** O que vem antes e diz que os dias não são até quando tomar: "a cada 3 dias", "retorno em 30 dias", "nos primeiros 7 dias", "receita válida por 6 meses" e a caixa. O servidor tem a mesma leitura, em `clinico/src/avisos.rs`: mudou uma, muda a outra. */
const ANTES = new RegExp(`\\b(?:em|cada|\\d+\\s*/|apos|ha|daqui a|dentro de|primeir[oa]s|(?:valid\\w+|vale)(?:\\W+(?:por|de|para|ate))?|${CAIXA})\\W*$`);
/** E o que vem depois: "5 dias por semana", "5 dias/semana", "1 dia sim, 1 dia não". */
const DEPOIS = /^(?:\s*\/\s*(?:sem|semana|mes)|\s+(?:(?:por|na|da|ao|no|do)\s+(?:semana|mes)|sim))\b/;
const NAO = /^\s+nao\b/;
/** Os dias, com o que os liga à frase: sem isso, tirar o prazo deixaria "para" ou "por até" sozinho. */
const DIAS = new RegExp(`(?:\\b(?:por|durante|para)\\s+)?(?:\\bate\\s+)?(?<![\\p{L}\\d,])(${PRAZO})`, 'gu');
/** O primeiro prazo de verdade: em "1 dia sim, 1 dia não, por 30 dias", os 30. */
function prazo(t: string): { de: number; numero: number; ate: number; dias: number } | null {
  const alterna = /\bsim\b/.test(t);
  for (const d of t.matchAll(DIAS)) {
    const ate = d.index + d[0].length, numero = ate - d[1]!.length, resto = t.slice(ate);
    if (!ANTES.test(t.slice(0, numero)) && !DEPOIS.test(resto) && !(alterna && NAO.test(resto))) return { de: d.index, numero, ate, dias: emDias(d[2]!, d[3]!) };
  }
  return null;
}
/** Para quantos dias é a caixa, quando a frase diz. */
function rende(t: string): number {
  for (const d of t.matchAll(DIAS)) if (RENDE.test(t.slice(0, d.index + d[0].length - d[1]!.length))) return emDias(d[2]!, d[3]!);
  return 0;
}
/** Onde estão, na frase, os dias e o uso contínuo, quando ela diz os dois ao mesmo tempo. */
export function doisPrazos(frase: string): { dias: [number, number]; sempre: [number, number]; fala: string } | null {
  const t = semAcento(frase);
  const s = /(?:\b(?:e|em|de)\s+)?(?:\buso\s+)?\bcontinuo\b/.exec(t);
  const p = s && !ETAPAS.test(t) ? prazo(t) : null;
  return s && p && { dias: [p.de, p.ate], sempre: [s.index, s.index + s[0].length], fala: frase.slice(p.numero, p.ate).toLowerCase() };
}
/** A frase lida por quem receita: com dois prazos ela não está completa, e nada se conta por ela. */
export function leInstrucao(frase: string): Leitura {
  const l = le(frase), t = semAcento(frase);
  const dois = doisPrazos(frase.normalize('NFC'))?.fala ?? '';
  if (dois) return { ...l, dois, quantidade: 0, completa: false };
  // O primeiro número com dias pode ser o intervalo ou o retorno: vale o que diz até quando. Em uso contínuo, sem
  // caixa dita, a quantidade é a de um mês.
  const dias = (!ETAPAS.test(t) && (prazo(t)?.dias || (l.continuo && (rende(t) || 30)))) || l.dias;
  // Fora do todo dia, vezes por dia não diz quantos são: quem receita escreve a quantidade. "21 dias, pausa de 7" são 21 seguidos.
  const certos = temDiasCertos(t.replace(/\b(?:pausa|descanso|ciclo)\w*/g, ' '));
  return { ...l, dois, dias, quantidade: certos ? 0 : Math.ceil(l.porDia * dias), completa: Boolean(l.dose && l.vezes && dias) };
}
