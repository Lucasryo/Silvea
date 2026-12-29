import { expect, it } from 'vitest';
import { injetaveisAntes } from './injetavel';

it('na sala de infusão o injetável vem primeiro, e o resto fica na ordem', () => {
  const l = ['Dipirona 1 g, comprimido', 'Dipirona 50 mg/ml, xarope', 'Dipirona 500 mg/ml, injetável'].map((nome) => ({ nome }));
  expect(injetaveisAntes(l).map((x) => x.nome)).toEqual(['Dipirona 500 mg/ml, injetável', 'Dipirona 1 g, comprimido', 'Dipirona 50 mg/ml, xarope']);
});
