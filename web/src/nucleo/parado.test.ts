import { expect, it } from 'vitest';
import { lembra, passou } from './parado';

it('trava no minuto do ajuste, nem antes nem com o relógio andando para trás', () => {
  expect(passou(0, 10 * 60_000 - 1, 10)).toBe(false);
  expect(passou(0, 10 * 60_000, 10)).toBe(true);
  expect(passou(5_000_000, 0, 10)).toBe(false);
  expect(passou(0, 1e12, 0)).toBe(false);
});
it('a presença é de uma pessoa só', () => {
  expect(lembra('ana 1000', 'ana')).toBe(1000);
  expect(lembra('ana 1000', 'bia')).toBe(null);
  expect(lembra('ana', 'ana')).toBe(null);
  expect(lembra('ana x', 'ana')).toBe(null);
  expect(lembra(null, 'ana')).toBe(null);
});
