/** A linha do tempo do corpo: as consultas de antes, a de hoje e a meta. */
import { diferenca, escreve } from '../../numero';
import { acha, idade, type Achado, type Medidas, type Pessoa } from './conta';
import type { Corpo } from './forma';
import { MEDIDAS, type Medida } from './malha';

export interface Parada { id: string; tipo: 'antes' | 'agora' | 'meta'; dia: string; /** ordem no tempo */ quando: number; nome: string; curto: string; v: Medidas }
export interface Quem { nascimento: string | null; sexo: string | null }
export const NOMES: Record<Medida, string> = { cintura: 'Cintura', quadril: 'Quadril', braco: 'Braço', panturrilha: 'Panturrilha' };
export const ESTIMADO: Record<Medida, string> = { cintura: 'estimada', quadril: 'estimado', braco: 'estimado', panturrilha: 'estimada' };
/** Mais que isto não cabe no dedo: ficam a primeira e as mais novas. */
const CABEM = 7;

const dm = (d: string): string => `${d.slice(8, 10)}/${d.slice(5, 7)}`;
export function paradasDe(antes: { em: string; valores: Record<string, number> }[], agora: Medidas, meta: { peso?: number } | null | undefined, hoje: string): Parada[] {
  const l = antes.filter((a) => ['peso', ...MEDIDAS].some((k) => a.valores[k])).sort((a, b) => a.em.localeCompare(b.em));
  const usa = l.length > CABEM ? [l[0]!, ...l.slice(1 - CABEM)] : l;
  const anos = new Set([...usa.map((a) => a.em.slice(0, 4)), hoje.slice(0, 4)]).size > 1;
  const r = usa.map((a, i): Parada => ({ id: `${a.em}#${i}`, tipo: 'antes', dia: a.em, quando: i, nome: `${dm(a.em)}/${a.em.slice(0, 4)}`, curto: anos ? `${dm(a.em)}/${a.em.slice(2, 4)}` : dm(a.em), v: a.valores }));
  r.push({ id: 'agora', tipo: 'agora', dia: hoje, quando: 98, nome: 'Hoje', curto: 'Hoje', v: agora });
  if (meta?.peso) r.push({ id: 'meta', tipo: 'meta', dia: hoje, quando: 99, nome: 'Meta', curto: 'Meta', v: { peso: meta.peso } });
  return r;
}
export const pessoaEm = (q: Quem, dia: string): Pessoa => ({ sexo: q.sexo === 'masculino' ? 1 : q.sexo === 'feminino' ? 0 : 0.5, idade: idade(q.nascimento, dia) ?? 35 });
/** Cada uma parte da anterior: o que não foi medido nela continua como estava. */
export function achaTodas(c: Corpo, l: Parada[], q: Quem, ja: Map<string, { v: string; r: Achado }>): Achado[] {
  const r: Achado[] = [];
  let mudou = '';
  for (const p of l) {
    const v = JSON.stringify([p.v.peso, p.v.altura, ...MEDIDAS.map((k) => p.v[k]), q.sexo, q.nascimento, mudou]);
    let a = ja.get(p.id);
    if (a?.v !== v) ja.set(p.id, (a = { v, r: acha(c, p.v, pessoaEm(q, p.dia), r.at(-1)?.estado) }));
    mudou = a.v.slice(0, 200);
    r.push(a.r);
  }
  return r;
}
/** Com quem comparar quando ninguém escolheu: hoje olha para a consulta anterior, e as outras olham para hoje. */
export function referencia(l: Parada[], i: number, escolhida: string | null): number {
  const e = escolhida ? l.findIndex((p) => p.id === escolhida) : -1;
  if (e >= 0 && e !== i) return e;
  const hoje = l.findIndex((p) => p.tipo === 'agora');
  return i === hoje ? hoje - 1 : hoje;
}
export const mudou = (a: number | null | undefined, b: number | null | undefined, casas = 1): string => (typeof a === 'number' && typeof b === 'number' ? diferenca(a, b, casas) || 'igual' : '');
/** A mesma coisa que o desenho mostra, em uma frase, para quem ouve a tela. */
export function emTexto(p: Parada): string {
  const m = MEDIDAS.map((k) => (p.v[k] ? `${NOMES[k].toLowerCase()} ${escreve(p.v[k], 1)} cm` : `${NOMES[k].toLowerCase()} ${ESTIMADO[k]} pelo desenho`));
  return `${p.nome}: ${[p.v.peso ? `peso ${escreve(p.v.peso)} kg` : 'peso não medido', ...m].join(', ')}.`;
}
