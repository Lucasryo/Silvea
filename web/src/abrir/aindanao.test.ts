import { describe, expect, it } from 'vitest';
import { aindaNao, numeroDe } from './aindanao';

describe('a profissão que ainda não abriu', () => {
  const so = [{ id: 'medica' as const }];
  it('segura quem veio do site, e nunca quem tem convite', () => {
    expect(aindaNao('?area=odonto', so, false)).toBe('odonto');
    expect([aindaNao('?area=medica', so, false), aindaNao('?area=odonto', so, true), aindaNao('', so, false), aindaNao('?area=toString', so, false)]).toEqual([null, null, null, null]);
  });
  it('só mostra a conversa quando o painel tem número', () => {
    expect(numeroDe('55 (11) 90000-0000', 'Olá!')).toBe('https://wa.me/5511900000000?text=Ol%C3%A1!');
    expect([numeroDe(null, 'x'), numeroDe('', 'x')]).toEqual(['', '']);
  });
});
