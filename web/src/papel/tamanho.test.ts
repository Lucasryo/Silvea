import { afterEach, expect, test, vi } from 'vitest';
import { lembra, lembrado } from './tamanho';

afterEach(() => vi.unstubAllGlobals());

test('lembra a impressora deste aparelho', () => {
  const g = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (k: string) => g.get(k) ?? null, setItem: (k: string, v: string) => void g.set(k, v) });
  expect(lembrado()).toBe('folha');
  lembra('bobina');
  expect(lembrado()).toBe('bobina');
  g.set('silvea:papel', 'outra coisa');
  expect(lembrado()).toBe('folha');
});

test('navegador que não guarda não quebra', () => {
  const nega = (): never => {
    throw new Error('negado');
  };
  vi.stubGlobal('localStorage', { getItem: nega, setItem: nega });
  lembra('bobina');
  expect(lembrado()).toBe('folha');
});
