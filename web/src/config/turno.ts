import type { Aberta } from '../gestao/tipos';
import { alta, diaDaSemana, hora, MESES, partes, somaDias } from '../nucleo/tempo';
import type { Bloqueio, Compromisso, Dia } from '../nucleo/tipos';
import { dias, ORDEM } from './abre';

/** O horário de quem atende: os dias iguais juntos, com o começo, o fim e as pausas. */
export interface Parada { de_min: number; ate_min: number }
export interface Bloco { dias: number[]; de_min: number; ate_min: number; pausas: Parada[] }

const doDia = (e: Aberta[], d: number): Aberta[] => e.filter((x) => x.dia === d).sort((a, b) => a.de_min - b.de_min);

/** Os turnos do servidor viram blocos. Os dias com a mesma hora e a mesma pausa ficam juntos, na ordem da semana. */
export function blocos(e: Aberta[]): Bloco[] {
  const g = new Map<string, Bloco>();
  for (const d of ORDEM) {
    const t = doDia(e, d);
    if (!t.length) continue;
    const k = t.map((x) => `${x.de_min} ${x.ate_min}`).join();
    const b = g.get(k);
    if (b) b.dias.push(d);
    else g.set(k, { dias: [d], de_min: t[0]!.de_min, ate_min: t.at(-1)!.ate_min, pausas: t.slice(1).map((x, i) => ({ de_min: t[i]!.ate_min, ate_min: x.de_min })).filter((p) => p.ate_min > p.de_min) });
  }
  return [...g.values()];
}

/** De volta para os turnos. O bloco sem dia não conta. */
export const turnos = (v: Bloco[]): Aberta[] =>
  v.flatMap((b) => {
    const p = [...b.pausas].sort((x, y) => x.de_min - y.de_min);
    const de = [b.de_min, ...p.map((x) => x.ate_min)], ate = [...p.map((x) => x.de_min), b.ate_min];
    return b.dias.flatMap((dia) => de.map((m, i) => ({ dia, de_min: m, ate_min: ate[i]! })));
  }).sort((x, y) => x.dia - y.dia || x.de_min - y.de_min);

/** O que impede de guardar, em uma frase. Vazio quando está certo. */
export function falta(v: Bloco[]): string {
  if (!v.some((b) => b.dias.length)) return 'Escolha ao menos um dia.';
  for (const b of v.filter((x) => x.dias.length)) {
    const em = v.length > 1 ? ` ${alta(dias(b.dias))}.` : '';
    if (b.ate_min <= b.de_min) return `O fim vem depois do começo.${em}`;
    let m = b.de_min;
    for (const p of [...b.pausas].sort((x, y) => x.de_min - y.de_min)) {
      if (p.ate_min <= p.de_min) return `A pausa acaba depois de começar.${em}`;
      if (p.de_min <= m || p.ate_min >= b.ate_min) return `A pausa fica dentro do horário.${em}`;
      m = p.ate_min;
    }
  }
  return '';
}

/** O dia sai do bloco em que estava e entra neste, ou só sai. */
export const viraDia = (v: Bloco[], n: number, d: number): Bloco[] => {
  const tinha = v[n]!.dias.includes(d);
  return v.map((b, i) => ({ ...b, dias: i === n && !tinha ? ORDEM.filter((x) => x === d || b.dias.includes(x)) : b.dias.filter((x) => x !== d) }));
};

const pausa = (p: Parada[]): string => (p.length ? `, com pausa das ${p.map((x) => `${hora(x.de_min)} às ${hora(x.ate_min)}`).join(' e das ')}` : '');
/** "Segunda a quinta, das 08:00 às 18:00, com pausa das 12:00 às 13:00. Sexta, das 08:00 às 12:00." */
export const fraseDoTurno = (e: Aberta[]): string =>
  blocos(e).map((b) => `${alta(dias(b.dias))}, das ${hora(b.de_min)} às ${hora(b.ate_min)}${pausa(b.pausas)}.`).join(' ') || 'Sem horário na agenda.';

/** A clínica de quem atende sozinho abre quando a pessoa atende: do primeiro turno ao último de cada dia. */
export const daClinica = (e: Aberta[]): Aberta[] => blocos(e).flatMap((b) => b.dias.map((dia) => ({ dia, de_min: b.de_min, ate_min: b.ate_min }))).sort((x, y) => x.dia - y.dia);

/** Atende quando a clínica abre, com ou sem pausa. */
export const segueAClinica = (e: Aberta[], clinica: Aberta[]): boolean => {
  const t = (v: Aberta[]): string => [...v].sort((x, y) => x.dia - y.dia).map((x) => `${x.dia} ${x.de_min} ${x.ate_min}`).join();
  return t(daClinica(e)) === t(clinica);
};
/** O horário da clínica com as pausas que a pessoa já faz, onde couberem. */
export const comoAClinica = (e: Bloco[], clinica: Aberta[]): Bloco[] =>
  blocos(clinica).map((c) => ({ ...c, pausas: (e.find((b) => b.dias.some((d) => c.dias.includes(d)))?.pausas ?? e[0]?.pausas ?? []).filter((p) => p.de_min > c.de_min && p.ate_min < c.ate_min) }));

/** Quem já está marcado e ficaria fora do horário novo. Encaixe já nasceu combinado fora dele. */
export const foraDoTurno = (c: Compromisso[], e: Aberta[], fuso: string): Compromisso[] =>
  c.filter((x) => {
    if (x.encaixe || (x.situacao !== 'marcado' && x.situacao !== 'confirmado')) return false;
    const de = partes(x.inicio, fuso), ate = partes(x.fim, fuso);
    return !doDia(e, diaDaSemana(de.dia)).some((t) => t.de_min <= de.min && (ate.dia > de.dia ? 1440 : ate.min) <= t.ate_min);
  });

/** Do primeiro ao último dia, contando os dois. */
export const quantosDias = (de: Dia, ate: Dia): number => Math.round((Date.parse(ate) - Date.parse(de)) / 86_400_000) + 1;

const doMes = (d: Dia): string => `${Number(d.slice(8))} de ${MESES[Number(d.slice(5, 7)) - 1]}`;
/** Os dias inteiros que um bloqueio fecha: "de 3 a 20 de janeiro". Nulo quando ele fecha só um pedaço do dia. */
export function diasFechados(b: Pick<Bloqueio, 'inicio' | 'fim'>, fuso: string): string | null {
  const a = partes(b.inicio, fuso), z = partes(b.fim, fuso);
  if (a.min || z.min || z.dia <= a.dia) return null;
  const ate = somaDias(z.dia, -1);
  if (ate === a.dia) return doMes(a.dia);
  return a.dia.slice(0, 7) === ate.slice(0, 7) ? `de ${Number(a.dia.slice(8))} a ${doMes(ate)}` : `de ${doMes(a.dia)} a ${doMes(ate)}`;
}
