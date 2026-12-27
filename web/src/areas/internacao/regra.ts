import type { Cuidado, Internado } from '../tipos';

const MIN = 60_000;
/** Depois de um "Fiz", os outros esperam este tempo: o cuidado feito muda de lugar, e o segundo clique cairia no vizinho. */
export const RESPIRO = 900;
export const falta = (c: Pick<Cuidado, 'proximo'>, agora: number): number => Math.round((Date.parse(c.proximo) - agora) / MIN);
/** Quanto do intervalo já passou, de 0 a 1. Sem nenhum feito, conta do intervalo inteiro antes do próximo. */
export function andou(c: Cuidado, agora: number): number {
  const fim = Date.parse(c.proximo), ini = c.ultimo ? Date.parse(c.ultimo.quando) : fim - c.a_cada_h * 60 * MIN;
  return fim <= ini ? 1 : Math.min(1, Math.max(0, (agora - ini) / (fim - ini)));
}
export function tempo(min: number): string {
  const q = Math.abs(min), h = Math.floor(q / 60), m = q % 60;
  return q < 60 ? `${q} min` : h < 24 ? (m && h < 6 ? `${h} h ${m}` : `${h} h`) : `${Math.floor(h / 24)} ${h < 48 ? 'dia' : 'dias'}`;
}
export const diz = (min: number): string => (min < 0 ? `atrasado ${tempo(min)}` : min === 0 ? 'agora' : `em ${tempo(min)}`);
const primeiro = (x: Internado): number => Math.min(...x.cuidados.map((c) => Date.parse(c.proximo)), Infinity);
/** O atrasado primeiro, depois quem vence antes. Dentro do box também. */
export const emOrdem = (l: Internado[]): Internado[] => l.map((x) => ({ ...x, cuidados: [...x.cuidados].sort((a, b) => a.proximo.localeCompare(b.proximo)) })).sort((a, b) => (primeiro(a) === primeiro(b) ? a.box.localeCompare(b.box, 'pt', { numeric: true }) : primeiro(a) - primeiro(b)));
export interface Parada { h: number; internado: string; texto: string; quem: string; box: string }
/** A ronda das próximas horas: cada cuidado aparece quantas vezes cair na janela, contando do próximo. */
export function ronda(l: Internado[], agora: number, horas: number): Parada[] {
  return l.flatMap((x) => x.cuidados.flatMap((c) => {
    const r: Parada[] = [];
    for (let h = Math.max(0, (Date.parse(c.proximo) - agora) / (60 * MIN)); h <= horas && r.length < 40; h += Math.max(0.25, c.a_cada_h)) r.push({ h, internado: x.id, texto: c.texto, quem: x.paciente.nome, box: x.box });
    return r;
  })).sort((a, b) => a.h - b.h);
}
/** Paradas a menos de 9 minutos uma da outra são a mesma volta pela sala. */
export function voltas(p: Parada[]): { h: number; p: Parada[] }[] {
  const r: { h: number; p: Parada[] }[] = [];
  for (const x of p) {
    const u = r.at(-1);
    if (u && x.h - u.h < 0.15) u.p.push(x);
    else r.push({ h: x.h, p: [x] });
  }
  return r;
}
