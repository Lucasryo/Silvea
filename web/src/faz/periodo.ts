import { sessao } from '../nucleo/sessao.svelte';
import { hora } from '../nucleo/tempo';
import type { Periodo } from './caso.svelte';
import { diaClaro } from './quando';

/** O período em palavras. À parte das regras: o editor do cartão só precisa disto. */
export function dizPeriodo(v: Periodo, abre?: number, fecha?: number): string {
  const d = diaClaro(v.dia, sessao.hoje);
  const inteiro = v.de === abre && v.fim === fecha;
  if (v.ate !== v.dia) return `${d} até ${diaClaro(v.ate, sessao.hoje).toLowerCase()}${inteiro ? '' : `, ${hora(v.de)} às ${hora(v.fim)}`}`;
  return `${d}, ${inteiro ? 'o dia todo' : `${hora(v.de)} às ${hora(v.fim)}`}`;
}
