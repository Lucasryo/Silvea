import { beforeEach, expect, test, vi } from 'vitest';
import { caminho, sai } from './envio';

const campo = { getBoundingClientRect: () => ({ left: 100, top: 700 }) } as unknown as HTMLElement;
beforeEach(() => vi.stubGlobal('matchMedia', () => ({ matches: false })));

test('a fala parte de onde a frase estava, uma vez só', () => {
  sai(campo);
  expect(caminho({ x: 400, y: 300 }, performance.now())).toBe('translate(-300px, 400px)');
  expect(caminho({ x: 400, y: 300 }, performance.now())).toBeNull();
});
test('frase velha não voa', () => {
  sai(campo);
  expect(caminho({ x: 0, y: 0 }, performance.now() + 1000)).toBeNull();
});
test('quem pediu menos movimento não vê nenhum', () => {
  vi.stubGlobal('matchMedia', () => ({ matches: true }));
  sai(campo);
  expect(caminho({ x: 0, y: 0 }, performance.now())).toBeNull();
});
