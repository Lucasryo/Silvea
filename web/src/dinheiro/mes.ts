import { MESES, somaDias } from '../nucleo/tempo';
import type { Dia } from '../nucleo/tipos';
import type { Mes } from './tipos';

/** Mês é texto `2026-12`, como na API. */
export const mesDe = (d: Dia): Mes => d.slice(0, 7);
export function somaMes(m: Mes, n: number): Mes {
  const t = Number(m.slice(0, 4)) * 12 + Number(m.slice(5)) - 1 + n;
  return `${String(Math.floor(t / 12)).padStart(4, '0')}-${String((t % 12) + 1).padStart(2, '0')}`;
}
export const primeiroDia = (m: Mes): Dia => `${m}-01`;
export const ultimoDia = (m: Mes): Dia => somaDias(primeiroDia(somaMes(m, 1)), -1);
export const nomeMes = (m: Mes): string => MESES[Number(m.slice(5)) - 1]!;
/** O ano só aparece quando não é o de hoje. */
export const mesFalado = (m: Mes, hoje: Dia): string => (m.slice(0, 4) === hoje.slice(0, 4) ? nomeMes(m) : `${nomeMes(m)} de ${m.slice(0, 4)}`);
export function diasDo(m: Mes): Dia[] {
  const n = Number(ultimoDia(m).slice(8));
  return Array.from({ length: n }, (_, i) => `${m}-${String(i + 1).padStart(2, '0')}`);
}
