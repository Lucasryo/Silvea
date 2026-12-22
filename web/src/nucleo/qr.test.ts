import { expect, it } from 'vitest';
import { qr } from './qr';

it('monta o quadro do tamanho certo, com os três olhos', () => {
  for (const [n, lado] of [[5, 21], [60, 33], [100, 41], [200, 57], [410, 77]] as const) {
    const m = qr('a'.repeat(n));
    expect(m).toHaveLength(lado);
    for (const [y, x] of [[0, 0], [0, lado - 7], [lado - 7, 0]] as const) expect(m[y]!.slice(x, x + 7).every(Boolean)).toBe(true);
    expect(m[lado - 8]![8]).toBe(true);
  }
  expect(() => qr('a'.repeat(413))).toThrow();
});
