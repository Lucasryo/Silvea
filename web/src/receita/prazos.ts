import { semAcento } from '../nucleo/texto';
import { leInstrucao as le, PAL, TEMPO, type Leitura as Lida } from './tomar';

export interface Leitura extends Lida {
  /** `7 dias`, quando a frase também diz uso contínuo: são dois prazos, e só quem receita sabe qual vale. */
  dois: string;
}
/** Em etapas ou com pausa, os dois prazos cabem na mesma frase: "por 7 dias, depois uso contínuo", "21 dias, pausa de 7". */
const ETAPAS = /\bdepois\b(?! d[aeo]s?\b)|\bem seguida\b|\bpausa|\bintervalo\b|\bciclos?\b/;
/** O que tem dias e não diz até quando: "a cada 3 dias", "retorno em 30 dias", "5 dias por semana". */
const NAO_E_PRAZO = /\b(?:em|cada|apos|ha|daqui a|dentro de)\s*$/;
const NA_SEMANA = /^\s+(?:por|na|da|ao|no|do)\s+(?:semana|mes)\b/;
/** Onde estão, na frase, os dias e o uso contínuo, quando ela diz os dois ao mesmo tempo. */
export function doisPrazos(frase: string): { dias: [number, number]; sempre: [number, number]; fala: string } | null {
  const t = semAcento(frase);
  const s = /(?:\b(?:e|em|de)\s+)?(?:\buso\s+)?\bcontinuo\b/.exec(t);
  if (!s || ETAPAS.test(t)) return null;
  for (const d of t.matchAll(new RegExp(`(?:\\b(?:por|durante)\\s+)?(?<![\\p{L}\\d,])((?:${PAL})\\s*(?:${TEMPO}))\\b`, 'gu'))) {
    const fim = d.index + d[0].length;
    if (!NAO_E_PRAZO.test(t.slice(0, d.index)) && !NA_SEMANA.test(t.slice(fim))) return { dias: [d.index, fim], sempre: [s.index, s.index + s[0].length], fala: frase.slice(fim - d[1]!.length, fim).toLowerCase() };
  }
  return null;
}
/** A frase lida por quem receita: com dois prazos ela não está completa, e nada se conta por ela. */
export function leInstrucao(frase: string): Leitura {
  const l = le(frase);
  const dois = doisPrazos(frase.normalize('NFC'))?.fala ?? '';
  return dois ? { ...l, dois, quantidade: 0, completa: false } : { ...l, dois };
}
