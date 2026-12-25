import { alta, diaCurto, diaDaSemana, hora, horaDe, instante, MESES, partes, segunda, SEMANA, somaDias } from '../nucleo/tempo';
import { lista } from '../nucleo/texto';
import type { Dia, Id, Instante } from '../nucleo/tipos';

/** De quantas em quantas semanas. Mais que isso é retorno, não série. */
export type Cada = 1 | 2 | 4;
export const CADA: { v: Cada; t: string }[] = [{ v: 1, t: 'Toda semana' }, { v: 2, t: 'A cada 2 semanas' }, { v: 4, t: 'A cada 4 semanas' }];
/** Uma escrita só para cada instante: o servidor e o navegador escrevem a mesma hora de jeitos diferentes. */
export const chaveDe = (i: Instante | number): Instante => new Date(i).toISOString().replace('.000Z', 'Z');
export const MAIOR = 60;

export interface Regra { dias: number[]; cada: Cada; vezes: number; ate: Dia | null }
export interface VagaPerto { inicio: Instante; profissional_id: Id }
export interface Ponto { inicio: Instante; livre: boolean; por_que: 'ocupado' | 'bloqueado' | 'fora_do_horario' | null; motivo: string | null; perto: VagaPerto[] }

/** Os dias da série, do primeiro em diante. Quem pula uma data ganha outra no fim: dez sessões continuam dez. */
export function datas(comeco: Dia, r: Regra, puladas: ReadonlySet<Dia> = new Set()): Dia[] {
  const dias = [...new Set(r.dias)].sort((a, b) => ((a + 6) % 7) - ((b + 6) % 7));
  const v: Dia[] = [];
  if (!dias.length) return v;
  const alvo = r.ate ? MAIOR : Math.min(r.vezes, MAIOR);
  const primeira = segunda(comeco);
  for (let s = 0; s < 120 && v.length < alvo; s += r.cada)
    for (const d of dias) {
      const dia = somaDias(primeira, s * 7 + ((d + 6) % 7));
      if (dia < comeco || puladas.has(dia)) continue;
      if (r.ate && dia > r.ate) return v;
      if (v.length < alvo) v.push(dia);
    }
  return v;
}

/** Ocupado e fechado o banco recusa. Fora do expediente a pessoa pode combinar com quem atende. */
export const impede = (p: Ponto | undefined): boolean => !!p && !p.livre && p.por_que !== 'fora_do_horario';
export function porque(p: Ponto): string {
  if (p.por_que === 'bloqueado') return p.motivo ? `fechado: ${p.motivo}` : 'horário fechado';
  return p.por_que === 'ocupado' ? 'já tem gente' : p.por_que === 'fora_do_horario' ? 'fora do expediente' : 'livre';
}

/** "terça e quinta às 14:00, a cada 2 semanas". */
export function falaRegra(r: Regra, min: number): string {
  const dias = [...r.dias].sort((a, b) => ((a + 6) % 7) - ((b + 6) % 7)).map((d) => SEMANA[d]!);
  const toda = r.cada === 1 ? `${r.dias.every((d) => d === 0 || d === 6) ? 'todo' : 'toda'} ` : '';
  return `${toda}${lista(dias)} às ${hora(min)}${r.cada === 1 ? '' : `, a cada ${r.cada} semanas`}`;
}

/** As datas em grupos de mês, para caber sessenta numa olhada. */
export function porMes<T extends { inicio: Instante }>(v: T[], fuso: string): { mes: string; itens: T[] }[] {
  const m: { mes: string; itens: T[] }[] = [];
  for (const x of v) {
    const mes = alta(MESES[+partes(x.inicio, fuso).dia.slice(5, 7) - 1]!);
    const u = m.at(-1);
    if (u?.mes === mes) u.itens.push(x);
    else m.push({ mes, itens: [x] });
  }
  return m;
}
/** "ter, 12/01 às 14:00". */
export function dataFalada(i: Instante, fuso: string): string {
  const { dia } = partes(i, fuso);
  return `${SEMANA[diaDaSemana(dia)]!.slice(0, 3)}, ${diaCurto(dia)} às ${horaDe(i, fuso)}`;
}

/** O passeio inteiro da série quando um dos horários muda: todos andam a mesma distância, na hora do relógio. */
export function anda(v: { id: Id; inicio: Instante }[], de: Instante, para: Instante, fuso: string): { id: Id; inicio: Instante }[] {
  const [a, b] = [partes(de, fuso), partes(para, fuso)];
  const dias = Math.round((Date.parse(`${b.dia}T00:00Z`) - Date.parse(`${a.dia}T00:00Z`)) / 86_400_000);
  return v.map((x) => {
    const p = partes(x.inicio, fuso);
    const soma = p.min + b.min - a.min;
    const vira = Math.floor(soma / 1440);
    return { id: x.id, inicio: instante(somaDias(p.dia, dias + vira), soma - vira * 1440, fuso) };
  });
}
