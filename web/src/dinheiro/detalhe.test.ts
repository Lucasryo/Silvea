import { expect, it } from 'vitest';
import { detalheFalado } from './detalhe';

it('o item que veio da arcada se lê em palavras, na tela e no celular', () => {
  expect(detalheFalado('Restauração, dente 46', { dente: 46, faces: ['O', 'D'], visita: 2 })).toBe('Faces O e D, na 2ª visita');
  expect(detalheFalado('Coroa', { dente: 11, faces: [] })).toBe('Dente 11');
  expect(detalheFalado('Coroa, dente 11', { dente: 11, faces: [], visita: 1 })).toBe('');
  expect(detalheFalado('Clareamento', ' em casa ')).toBe('em casa');
  expect(detalheFalado('Clareamento', null)).toBe('');
});
