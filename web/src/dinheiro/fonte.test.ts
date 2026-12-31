import { afterEach, beforeEach, expect, it, vi } from 'vitest';

type Ouvinte = (d: unknown) => void;
const ouve: Record<string, Set<Ouvinte>> = {};
vi.mock('../nucleo/api', () => ({ le: vi.fn(), recado: String }));
vi.mock('../nucleo/sessao.svelte', () => ({
  aoVivo: { ouve: (t: string, f: Ouvinte) => ((ouve[t] ??= new Set()).add(f), () => ouve[t]!.delete(f)) },
}));
const { vigia } = await import('./fonte.svelte');
const avisa = (t: string, d: unknown = {}): void => ouve[t]?.forEach((f) => f(d));

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

it('o horário vem num aviso só dele, e quem o pediu ouve: uma vez para os avisos seguidos', () => {
  const faz = vi.fn();
  const para = vigia(['caixa', 'compromisso'], faz);
  for (let i = 0; i < 5; i++) avisa('compromisso', { id: 'c1' });
  avisa('mudou', { tipo: 'caixa' });
  avisa('mudou', { tipo: 'estoque' });
  vi.advanceTimersByTime(1000);
  expect(faz.mock.calls).toEqual([[['compromisso', 'caixa']]]);
  avisa('compromisso');
  vi.advanceTimersByTime(1000);
  expect(faz.mock.lastCall).toEqual([['compromisso']]);
  avisa('compromisso');
  para();
  avisa('compromisso');
  vi.advanceTimersByTime(1000);
  expect(faz).toHaveBeenCalledTimes(2);
  expect(Object.values(ouve).every((s) => !s.size)).toBe(true);
});
it('quem não pediu o horário não busca por causa dele', () => {
  const faz = vi.fn();
  const para = vigia(['caixa'], faz);
  avisa('compromisso');
  vi.advanceTimersByTime(1000);
  expect(faz).not.toHaveBeenCalled();
  para();
});
