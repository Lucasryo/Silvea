import { feriados } from '../config/abre';
import type { Dia } from '../nucleo/tipos';

/** Seis por dia, da manhã e da tarde: só as primeiras seriam todas de manhã. Falta de um lado, sobra do outro. */
export function poucas<T extends { min: number }>(l: T[]): T[] {
  const cedo = l.filter((x) => x.min < 720), tarde = l.filter((x) => x.min >= 720);
  const n = Math.max(3, 6 - tarde.length);
  return [...cedo.slice(0, n), ...tarde.slice(0, 6 - Math.min(n, cedo.length))];
}
/** Os três próximos dias com vaga. Feriado nacional não se oferece: quem atende nele marca pela agenda. */
export function tresDias<T extends { dia: Dia; min: number }>(l: T[]): [Dia, T[]][] {
  const m = new Map<Dia, T[]>();
  for (const x of l) m.set(x.dia, [...(m.get(x.dia) ?? []), x]);
  const todos = [...m], uteis = todos.filter(([d]) => !feriados(Number(d.slice(0, 4))).some((f) => f.dia === d));
  return (uteis.length ? uteis : todos).slice(0, 3).map(([d, v]) => [d, poucas(v)]);
}
