import { describe, expect, it } from 'vitest';
import { frase, sobra } from './limite';

describe('o limite do campo', () => {
  it('conta o que ficaria de fora, e troca do trecho escolhido não conta duas vezes', () => {
    expect(sobra(490, 0, 10, 500)).toBe(0);
    expect(sobra(490, 0, 30, 500)).toBe(20);
    expect(sobra(500, 100, 100, 500)).toBe(0);
    expect(sobra(500, 0, 1, 500)).toBe(1);
  });
  it('não fala nada em campo de código, hora e número', () => expect(sobra(6, 0, 1, 6)).toBe(0));
  it('diz quanto cabe e o que aconteceu', () => {
    expect(frase(4000, true)).toBe('Cabem 4.000 letras aqui. O fim do que você colou ficou de fora.');
    expect(frase(500, false)).toBe('Cabem 500 letras aqui. Encurte para continuar escrevendo.');
  });
});
