import { expect, it } from 'vitest';
import { acende, naoUsei } from './acesa';

const c = (t: string, trecho?: string, v: unknown = t) => ({ k: 'x', t, trecho, v });
it('só diz que não usou o que não está em campo nenhum', () => {
  expect(naoUsei('restauração', [c('Restauração, hoje às 10:00')])).toBe('');
  expect(naoUsei('restauração, sinal', [c('Restauração, hoje às 10:00')])).toBe('sinal');
  expect(naoUsei('restauração', [c('Restauração', undefined, null)])).toBe('restauração');
  expect(naoUsei('luz de dezembro', [c('Luz')])).toBe('luz de dezembro');
  expect(naoUsei(undefined, [])).toBe('');
});
it('acende o que virou campo e risca o resto', () => {
  expect(acende('marca a Nair banho', [{ k: 'quem', trecho: 'Nair' }], 'banho').map((x) => [x.t, x.k])).toEqual([['marca a ', ''], ['Nair', 'quem'], [' ', ''], ['banho', '-']]);
});
