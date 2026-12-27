import { describe, expect, it } from 'vitest';
import { deOnde } from './gaveta';

describe('de onde vem o dinheiro da gaveta', () => {
  it('conta o que outra pessoa devolveu e pagou, e a soma é a da gaveta', () => {
    const linhas = deOnde({ seu: 35_000, de_outros: 0, devolvido: 4_000, pago: 3_745 });
    expect(linhas).toEqual([
      ['Você recebeu', 35_000],
      ['Devolvido a quem pagou', -4_000],
      ['Pago em dinheiro', -3_745],
    ]);
    expect(linhas.reduce((s, [, v]) => s + v, 0)).toBe(27_255);
  });

  it('mostra o que outra pessoa recebeu', () => {
    expect(deOnde({ seu: 0, de_outros: 5_000, devolvido: 0, pago: 0 })).toEqual([['Outras pessoas receberam', 5_000]]);
  });

  it('cala quando só esta pessoa mexeu na gaveta', () => {
    expect(deOnde({ seu: 35_000, de_outros: 0, devolvido: 0, pago: 0 })).toEqual([]);
  });
});
