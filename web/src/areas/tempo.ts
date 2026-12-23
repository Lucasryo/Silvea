import type { Dia } from '../nucleo/tipos';
import { diaCheio } from '../nucleo/tempo';

const n = (a: Dia, b: Dia): number => Math.round((Date.parse(b) - Date.parse(a)) / 86_400_000);
/** "há 28 dias", "hoje", "em 12 dias": quanto tempo entre um dia e hoje, sem ninguém fazer conta. */
export function faltaOuFaz(dia: Dia, hoje: Dia): string {
  const d = n(hoje, dia);
  if (!d) return 'hoje';
  if (d === 1) return 'amanhã';
  if (d === -1) return 'ontem';
  const q = Math.abs(d);
  const t = q < 60 ? `${q} dias` : q < 730 ? `${Math.round(q / 30.44)} meses` : `${Math.floor(q / 365.25)} anos`;
  return d > 0 ? `em ${t}` : `há ${t}`;
}
/** Idade de bicho e de criança: em semanas e meses enquanto é nova, em anos depois. */
export function idadeCurta(nasceu: Dia | null, hoje: Dia): string {
  if (!nasceu) return '';
  const d = n(nasceu, hoje);
  if (d < 0) return '';
  if (d < 60) return d < 14 ? `${d} ${d === 1 ? 'dia' : 'dias'}` : `${Math.floor(d / 7)} semanas`;
  const m = Math.floor(d / 30.4375);
  if (m < 24) return `${m} meses`;
  return `${Math.floor(d / 365.25)} anos`;
}
/** O dia de nascimento de quem só sabe dizer a idade. */
export function nascimentoDe(quanto: number, em: 'anos' | 'meses', hoje: Dia): Dia {
  const d = new Date(`${hoje}T12:00:00Z`);
  if (em === 'anos') d.setUTCFullYear(d.getUTCFullYear() - quanto);
  else d.setUTCMonth(d.getUTCMonth() - quanto);
  return d.toISOString().slice(0, 10);
}
export const ate = (dia: Dia, hoje: Dia): string => (dia < hoje ? `venceu ${faltaOuFaz(dia, hoje)}` : dia === hoje ? 'vence hoje' : `vence ${faltaOuFaz(dia, hoje)}`);
export { diaCheio };
