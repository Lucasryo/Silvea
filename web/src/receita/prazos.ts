import { semAcento } from '../nucleo/texto';
import { jaConferida, sobra } from './conta';
import { temDiasCertos } from './ritmo';
import { PAL } from './doses';
import { emDias, leInstrucao as le, PRAZO, type Leitura as Lida } from './tomar';

export interface Leitura extends Lida {
  /** `7 dias`, quando a frase também diz uso contínuo: são dois prazos, e só quem receita sabe qual vale. */
  dois: string;
  /** Os pedaços da frase que ninguém leu: número, medida ou palavra que muda a dose. Com um deles, o item não fica pronto. */
  sobra: string[];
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
const DIAS = new RegExp(`(?:\\b(?:por|durante|para)\\s+)?(?:\\bate\\s+)?(?:(?<![\\p{L}\\d,])(?:${PAL})\\s*(?:a|ou|-)\\s*)?(?<![\\p{L}\\d,])(${PRAZO})`, 'gu');
/** "Por 4 a 8 semanas": são dois prazos possíveis, e quem receita diz qual. */
const FAIXA = new RegExp(`(?:^|\\s)(?:${PAL})\\s*(?:a|ou|-)\\s*$`);
/** O primeiro prazo de verdade: em "1 dia sim, 1 dia não, por 30 dias", os 30. */
const todosOsPrazos = (t: string): { de: number; ate: number; dele: boolean }[] => {
  const alterna = /\bsim\b/.test(t);
  return [...t.matchAll(DIAS)].map((d) => {
    const ate = d.index + d[0].length, resto = t.slice(ate);
    return { de: d.index, ate, dele: !ANTES.test(t.slice(0, ate - d[1]!.length)) && !DEPOIS.test(resto) && !(alterna && NAO.test(resto)) };
  });
};
function prazo(t: string): { de: number; numero: number; ate: number; dias: number } | null {
  const alterna = /\bsim\b/.test(t);
  for (const d of t.matchAll(DIAS)) {
    const ate = d.index + d[0].length, numero = ate - d[1]!.length, resto = t.slice(ate);
    if (!ANTES.test(t.slice(0, numero)) && !DEPOIS.test(resto) && !(alterna && NAO.test(resto))) return { de: d.index, numero, ate, dias: FAIXA.test(t.slice(0, numero)) ? 0 : emDias(d[2]!, d[3]!) };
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
  const l = le(frase), t = semAcento(l.escrito), etapas = ETAPAS.test(t);
  const dois = doisPrazos(frase.normalize('NFC'))?.fala ?? '';
  // Fora do todo dia, vezes por dia não diz quantos são: quem receita escreve a quantidade. "21 dias, pausa de 7" são 21 seguidos.
  const certos = temDiasCertos(t.replace(/\b(?:pausa|descanso|ciclo)\w*/g, ' '));
  // "3 vezes por semana", "em dias alternados": naquele dia, uma vez, porque a frase só diz uma dose.
  const noDia = certos && l.dose > 0 && !l.vezes && !l.seNecessario;
  // O primeiro número com dias pode ser o intervalo ou o retorno: vale o que diz até quando. Em uso contínuo, sem
  // caixa dita, a quantidade é a de um mês.
  const p = prazo(t), dias = p ? p.dias : (l.continuo ? rende(t) || 30 : l.quando === 'dose única' ? 1 : 0);
  const livre = l.incerta || etapas, ditos = todosOsPrazos(t), dele = ditos.find((x) => x.dele);
  const resto = jaConferida(frase) ? [] : sobra(l.escrito, l.resto, livre, ditos.filter((x) => livre || dois || !x.dele || x === dele).map((x) => [x.de, x.ate]));
  const r = { ...l, dois, dias, sobra: resto, ...(noDia && { vezes: 1, quando: '1x por dia', doses: [] }) };
  if (dois) return { ...r, quantidade: 0, completa: false };
  return { ...r, quantidade: certos ? 0 : Math.ceil(l.porDia * dias), completa: Boolean(l.dose && r.vezes && dias) };
}
