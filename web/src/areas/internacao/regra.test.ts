import { expect, it } from 'vitest';
import type { Internado } from '../tipos';
import { andou, diz, emOrdem, falta, ronda, voltas } from './regra';

const agora = Date.parse('2026-12-21T13:00:00Z');
const em = (min: number): string => new Date(agora + min * 60_000).toISOString();
const caso = (box: string, c: [string, number, number][]): Internado => ({ id: box, box, paciente: { id: box, nome: box, especie: 'cao', tutor: { id: 't', nome: 'T', telefone: null } }, desde: em(-600), motivo: '', por: '', alta: null, versao: 1, cuidados: c.map(([texto, a_cada_h, min]) => ({ id: texto, texto, a_cada_h, proximo: em(min), ultimo: { quando: em(min - a_cada_h * 60), por: 'Teo', nota: null } })) });

it('o atrasado vem primeiro, no mural e no box', () => {
  const l = emOrdem([caso('Box 1', [['soro', 1, 40]]), caso('Box 3', [['peso', 24, 300], ['dor', 6, -25]]), caso('Box 2', [])]);
  expect(l.map((x) => x.box)).toEqual(['Box 3', 'Box 1', 'Box 2']);
  expect(l[0]!.cuidados.map((c) => c.texto)).toEqual(['dor', 'peso']);
});
it('diz o tempo que falta e o que passou', () => {
  expect([-25, 0, 12, 95, 480, 3000].map(diz)).toEqual(['atrasado 25 min', 'agora', 'em 12 min', 'em 1 h 35', 'em 8 h', 'em 2 dias']);
  const c = caso('B', [['x', 2, 30]]).cuidados[0]!;
  expect([falta(c, agora), andou(c, agora)]).toEqual([30, 0.75]);
  expect(andou({ ...c, proximo: em(-5) }, agora)).toBe(1);
});
it('a ronda repete o cuidado e junta o que cai na mesma volta', () => {
  const r = ronda([caso('A', [['soro', 2, 60]]), caso('B', [['dor', 8, 64], ['atrasado', 6, -90]])], agora, 6);
  expect(r.map((p) => [p.texto, Math.round(p.h * 10) / 10])).toEqual([['atrasado', 0], ['soro', 1], ['dor', 1.1], ['soro', 3], ['soro', 5], ['atrasado', 6]]);
  expect(voltas(r).map((v) => v.p.length)).toEqual([1, 2, 1, 1, 1]);
});
