import { describe, expect, it } from 'vitest';
import { aoLado } from './lugar';

const J = { w: 1440, h: 960 };
describe('lugar do pop-out', () => {
  it('prefere a direita, depois a esquerda', () => {
    expect(aoLado({ x: 100, y: 200, w: 300, h: 50 }, { w: 320, h: 300 }, J)).toEqual({ x: 412, y: 192 });
    expect(aoLado({ x: 1000, y: 200, w: 300, h: 50 }, { w: 320, h: 300 }, J)).toEqual({ x: 668, y: 192 });
  });
  it('nunca sai da janela', () => {
    for (const x of [0, 700, 1400]) {
      for (const y of [0, 500, 940]) {
        const p = aoLado({ x, y, w: 40, h: 40 }, { w: 380, h: 500 }, J);
        expect(p.x).toBeGreaterThanOrEqual(12);
        expect(p.y).toBeGreaterThanOrEqual(12);
        expect(p.x + 380).toBeLessThanOrEqual(1428);
        expect(p.y + 500).toBeLessThanOrEqual(948);
      }
    }
  });
});
