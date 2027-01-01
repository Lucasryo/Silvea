import type { Aberta } from '../gestao/tipos';
import { hora, SEMANA, somaDias } from '../nucleo/tempo';
import { lista } from '../nucleo/texto';
import type { Dia } from '../nucleo/tipos';

/** De segunda a domingo, como a clínica pensa a semana. */
export const ORDEM = [1, 2, 3, 4, 5, 6, 0];

/** "segunda a sexta", "sábado e domingo", "segunda, quarta e sexta". */
export function dias(v: number[]): string {
  const p = v.map((d) => ORDEM.indexOf(d)).sort((a, b) => a - b);
  const seguidos = p.length > 2 && p.every((x, i) => i === 0 || x === p[i - 1]! + 1);
  return seguidos ? `${SEMANA[ORDEM[p[0]!]!]} a ${SEMANA[ORDEM[p.at(-1)!]!]}` : lista(p.map((x) => SEMANA[ORDEM[x]!]!));
}

/** A semana inteira numa frase, juntando os dias iguais. */
export function fraseDaSemana(v: Aberta[]): string {
  if (!v.length) return 'A clínica ainda não tem horário.';
  const g = new Map<string, number[]>();
  for (const d of ORDEM) {
    const a = v.find((x) => x.dia === d);
    if (a) g.set(`${hora(a.de_min)} às ${hora(a.ate_min)}`, [...(g.get(`${hora(a.de_min)} às ${hora(a.ate_min)}`) ?? []), d]);
  }
  return `Abre ${lista([...g].map(([h, d]) => `${d.length === 1 && d[0] !== 0 && d[0] !== 6 ? 'na' : d.length === 1 ? 'no' : 'de'} ${dias(d)} das ${h}`))}.`;
}

function pascoa(ano: number): Dia {
  const a = ano % 19, b = Math.floor(ano / 100), c = ano % 100;
  const h = (19 * a + b - Math.floor(b / 4) - Math.floor((b - Math.floor((b + 8) / 25) + 1) / 3) + 15) % 30;
  const l = (32 + 2 * (b % 4) + 2 * Math.floor(c / 4) - h - (c % 4)) % 7;
  const m = Math.floor((a + 11 * h + 22 * l) / 451);
  const mes = Math.floor((h + l - 7 * m + 114) / 31), dia = ((h + l - 7 * m + 114) % 31) + 1;
  return `${ano}-${String(mes).padStart(2, '0')}-${String(dia).padStart(2, '0')}`;
}
/** Carnaval e Corpus Christi são ponto facultativo: a Silvea lembra, e fechar é escolha da clínica. */
export interface Feriado { dia: Dia; nome: string; facultativo?: true }
/** Os feriados nacionais do ano, que já nascem fechados, e os dois facultativos. */
export function feriados(ano: number): Feriado[] {
  const p = pascoa(ano);
  const f = (d: string, nome: string): Feriado => ({ dia: `${ano}-${d}`, nome });
  return [f('01-01', 'Ano-novo'), { dia: somaDias(p, -47), nome: 'Carnaval', facultativo: true } as const, { dia: somaDias(p, -2), nome: 'Sexta-feira Santa' }, f('04-21', 'Tiradentes'), f('05-01', 'Dia do Trabalho'), { dia: somaDias(p, 60), nome: 'Corpus Christi', facultativo: true } as const, f('09-07', 'Independência'), f('10-12', 'Nossa Senhora Aparecida'), f('11-02', 'Finados'), f('11-15', 'Proclamação da República'), f('11-20', 'Consciência Negra'), f('12-25', 'Natal')].sort((x, y) => (x.dia < y.dia ? -1 : 1));
}
/** Os próximos que ainda não estão na lista da clínica. */
export const sugere = (hoje: Dia, tem: Dia[]): Feriado[] =>
  [...feriados(Number(hoje.slice(0, 4))), ...feriados(Number(hoje.slice(0, 4)) + 1)].filter((x) => x.dia > hoje && !tem.includes(x.dia)).slice(0, 5);
