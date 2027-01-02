/** As palavras da unidade. À parte da leitura da frase: a infusão e a busca de remédio só precisam disto. */
import { semAcento } from '../nucleo/texto';

const INVARIAVEL = /^(ml|mg|g)$/;
export function unidades(un: string, n: number): string {
  if (n <= 1 || INVARIAVEL.test(un)) return un;
  return un.endsWith('ão') ? `${un.slice(0, -2)}ões` : /[rz]$/.test(un) ? `${un}es` : `${un}s`;
}
export const feminina = (un: string): boolean => /a$|ão$|^colher|^dose/.test(un);
/** `meio comprimido`, `2 cápsulas`. */
export function doseFalada(dose: number, un: string): string {
  if (dose === 0.5) return `${feminina(un) ? 'meia' : 'meio'} ${un}`;
  return `${String(dose).replace('.', ',')} ${unidades(un, dose)}`;
}
/** A forma que já está no nome diz a unidade: pomada se aplica, colírio se pinga. */
const PELA_FORMA: [RegExp, string][] = [
  [/\b(?:pomada|creme|gel|locao|unguento)\b|\b(?:aplic|passar)/, 'aplicação'], [/\b(?:colirio|gotas|gts)\b|\bpingar\b/, 'gota'], [/\b(?:xarope|xpe|suspensao|susp|solucao oral)\b/, 'ml'], [/\bspray\b/, 'jato'], [/\binsulina\b/, 'unidade'],
];
export const unidadeDaForma = (t: string): string => PELA_FORMA.find(([r]) => r.test(semAcento(t)))?.[1] ?? '';
/** O que a pessoa escolhe quando o nome não diz em que se toma. */
export const UNIDADES = ['comprimido', 'cápsula', 'gota', 'ml', 'jato', 'aplicação', 'ampola', 'sachê', 'unidade'] as const;
