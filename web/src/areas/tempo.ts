import type { Dia } from '../nucleo/tipos';
import { diaCheio, idadeCurta, mesesDe } from '../nucleo/tempo';

const n = (a: Dia, b: Dia): number => Math.round((Date.parse(b) - Date.parse(a)) / 86_400_000);
/** "há 28 dias", "hoje", "em 12 dias": quanto tempo entre um dia e hoje, sem ninguém fazer conta. */
export function faltaOuFaz(dia: Dia, hoje: Dia): string {
  const d = n(hoje, dia);
  if (!d) return 'hoje';
  if (d === 1) return 'amanhã';
  if (d === -1) return 'ontem';
  const q = Math.abs(d);
  const t = q < 60 ? `${q} dias` : q < 730 ? `${Math.round(q / 30.44)} meses` : `${Math.max(2, Math.floor((d > 0 ? mesesDe(hoje, dia) : mesesDe(dia, hoje)) / 12))} anos`;
  return d > 0 ? `em ${t}` : `há ${t}`;
}
/** O dia de nascimento de quem só sabe dizer a idade. */
export function nascimentoDe(quanto: number, em: 'anos' | 'meses', hoje: Dia): Dia {
  const [a, m, dia] = hoje.split('-').map(Number) as [number, number, number];
  const t = a * 12 + m - 1 - quanto * (em === 'anos' ? 12 : 1), ano = Math.floor(t / 12), mes = (t % 12) + 1;
  // O mês pode ser mais curto que o de hoje: vale o último dia dele.
  const fim = new Date(Date.UTC(ano, mes, 0)).getUTCDate();
  return `${ano}-${String(mes).padStart(2, '0')}-${String(Math.min(dia, fim)).padStart(2, '0')}`;
}
export const ate = (dia: Dia, hoje: Dia): string => (dia < hoje ? `venceu ${faltaOuFaz(dia, hoje)}` : dia === hoje ? 'vence hoje' : `vence ${faltaOuFaz(dia, hoje)}`);
export { diaCheio, idadeCurta };
