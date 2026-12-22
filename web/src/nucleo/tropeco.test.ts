import { describe, expect, it } from 'vitest';
import { pilhaDe, textoDe } from './tropeco';

describe('o que sai da tela quando ela quebra', () => {
  it('leva a mensagem só quando ela é sobre o código', () => {
    expect(textoDe(new TypeError('x is not a function'))).toBe('TypeError: x is not a function');
    expect(textoDe(new Error('Nair Coelho não tem telefone'))).toBe('Error');
    expect(textoDe('Nair Coelho')).toBe('A tela quebrou sem dizer por quê');
  });
  it('leva do rastro só arquivo e linha', () => {
    const e = new TypeError('x');
    e.stack = 'TypeError: x\n  at salva (http://lumiar.silvea.com.br/assets/Agenda-B1x.js?t=9:12:7)\n  at http://lumiar.silvea.com.br/assets/app.js:1:200';
    expect(pilhaDe(e)).toBe('Agenda-B1x.js:12:7\napp.js:1:200');
    expect(pilhaDe('texto')).toBe('');
  });
});
