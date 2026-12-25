import { expect, it } from 'vitest';
import { dentro, fora } from './quadro';

it('o ponto que um aponta é o ponto que o outro vê, em telas de proporção diferente', () => {
  const p = dentro(300, 200, { width: 800, height: 400 }, 400, 400)!;
  expect(p).toEqual({ x: 0.25, y: 0.5 });
  expect(fora(p.x, p.y, { width: 390, height: 800 }, 400, 400)).toEqual({ x: 97.5, y: 400 });
});
it('apontar na sobra não aponta nada', () => {
  expect(dentro(10, 200, { width: 800, height: 400 }, 400, 400)).toBeNull();
  expect(dentro(10, 10, { width: 800, height: 400 }, 0, 0)).toBeNull();
});
