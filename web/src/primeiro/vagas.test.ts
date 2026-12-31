import { expect, test } from 'vitest';
import { poucas, tresDias } from './vagas';

const horas = (...h: number[]): { min: number }[] => h.map((x) => ({ min: x * 60 }));
const dito = (l: { min: number }[]): number[] => l.map((x) => x.min / 60);

test('mostra manhã e tarde, e completa com o lado que tem', () => {
  expect(dito(poucas(horas(8, 9, 10, 11, 12, 13, 14, 15, 16, 17)))).toEqual([8, 9, 10, 12, 13, 14]);
  expect(dito(poucas(horas(8, 9, 10, 11, 12)))).toEqual([8, 9, 10, 11, 12]);
  expect(dito(poucas(horas(7, 8, 9, 10, 11)))).toEqual([7, 8, 9, 10, 11]);
  expect(dito(poucas(horas(11, 13, 14, 15, 16, 17, 18)))).toEqual([11, 13, 14, 15, 16, 17]);
  expect(poucas([])).toEqual([]);
});
test('pula o feriado nacional, a não ser que só haja ele', () => {
  const v = (dia: string) => ({ dia, min: 480 });
  expect(tresDias(['2026-12-31', '2027-01-01', '2027-01-04', '2027-01-05'].map(v)).map(([d]) => d)).toEqual(['2026-12-31', '2027-01-04', '2027-01-05']);
  expect(tresDias([v('2027-01-01')]).map(([d]) => d)).toEqual(['2027-01-01']);
});
