import { dias, ORDEM } from '../config/abre';
import type { Aberta } from '../gestao/tipos';

/** Os horários como se diz em voz alta: os dias iguais juntos, e a pausa de quem atende. */
export interface Parada { de_min: number; ate_min: number }
export interface Junto { dias: number[]; de_min: number; ate_min: number }

/** Os dias que abrem na mesma hora viram um pedaço só da frase, na ordem da semana. */
export function juntos(v: Aberta[]): Junto[] {
  const g: Junto[] = [];
  for (const d of ORDEM) {
    const a = v.find((x) => x.dia === d);
    if (!a) continue;
    const j = g.find((x) => x.de_min === a.de_min && x.ate_min === a.ate_min);
    if (j) j.dias.push(d);
    else g.push({ dias: [d], de_min: a.de_min, ate_min: a.ate_min });
  }
  return g;
}
export const separa = (g: Junto[]): Aberta[] => g.flatMap((j) => j.dias.map((dia) => ({ dia, de_min: j.de_min, ate_min: j.ate_min }))).sort((a, b) => a.dia - b.dia);

/** "de segunda a sexta", "no sábado", "na terça", "todos os dias". */
export function quais(v: number[]): string {
  if (v.length === 7) return 'todos os dias';
  if (v.length === 1) return `${v[0] === 0 || v[0] === 6 ? 'no' : 'na'} ${dias(v)}`;
  const t = dias(v);
  return t.includes(' a ') ? `de ${t}` : `${v.every((d) => d === 0 || d === 6) ? 'no' : 'na'} ${t}`;
}
/** Troca os dias de um pedaço. O dia que era de outro pedaço muda de lugar, e pedaço sem dia some. */
export function trocaDias(g: Junto[], n: number, v: number[]): Junto[] {
  return g.map((j, i) => (i === n ? { ...j, dias: v } : { ...j, dias: j.dias.filter((d) => !v.includes(d)) })).filter((j) => j.dias.length);
}
/** O começo de cada vaga de um dia. A pausa só vale quando cabe inteira dentro dele, como no servidor. */
export function vagas(a: Parada, pausa: Parada | null, dura: number): number[] {
  const p = pausa && pausa.de_min > a.de_min && pausa.ate_min < a.ate_min ? pausa : null;
  const turnos = p ? [[a.de_min, p.de_min], [p.ate_min, a.ate_min]] : [[a.de_min, a.ate_min]];
  return turnos.flatMap(([de, ate]) => Array.from({ length: Math.max(0, Math.floor((ate! - de!) / dura)) }, (_, i) => de! + i * dura));
}
