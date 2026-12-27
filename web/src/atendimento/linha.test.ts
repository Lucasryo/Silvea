import { expect, it } from 'vitest';
import type { Alergia, AlergiaContada } from '../nucleo/tipos';
import { alergiaContada } from './linha';

const contou = (...s: string[]): AlergiaContada[] => s.map((substancia, i) => ({ id: String(i), substancia, reacao: null, em: '2026-12-27T12:00:00Z' }));
const ficha = (...s: string[]): Alergia[] => s.map((substancia, i) => ({ id: String(i), substancia, reacao: null, gravidade: 'desconhecida', registrada_em: '2026-12-01T12:00:00Z' }));

it('aponta o que a pessoa contou e a ficha não tem', () => {
  expect(alergiaContada(contou('Dipirona'), [])).toBe('Dipirona');
  expect(alergiaContada(contou('Penicilina', 'Látex'), ficha('penicilina'))).toBe('Látex');
});
it('cala quando já está na ficha, com ou sem acento, e quando ninguém contou', () => {
  expect(alergiaContada(contou('Latex'), ficha('Látex'))).toBeUndefined();
  expect(alergiaContada([], ficha('Iodo'))).toBeUndefined();
});
