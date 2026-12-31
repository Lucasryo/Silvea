import { expect, test } from 'vitest';
import { caixa, daProva, doLink } from './caixa';

test('abre a caixa que o endereço diz, e só ela', () => {
  expect(caixa(' Lia@Gmail.com ')?.nome).toBe('Gmail');
  expect(caixa('davi@hotmail.com.br')?.nome).toBe('Outlook');
  for (const e of ['lia@lumiar.exemplo', 'lia@gmail.com.exemplo', 'lia', '']) expect(caixa(e), e).toBeNull();
  expect(caixa('lia@yahoo.com.br')!.onde).not.toContain('lia');
});

test('só o segredo inteiro do link serve', () => {
  const t = 'a1'.repeat(32);
  expect(doLink(`#nova=${t}`)).toBe(t);
  for (const p of ['', '#nova=', `#nova=${t}0`, `#chegada=${t}`, `#nova=${t.toUpperCase()}`]) expect(doLink(p), p).toBeNull();
});
test('o link que confirma o e-mail é outro, e um não passa pelo outro', () => {
  const t = 'a1'.repeat(32);
  expect(daProva(`#prova=${t}`)).toBe(t);
  for (const p of ['', '#prova=', `#prova=${t}0`, `#nova=${t}`]) expect(daProva(p), p).toBeNull();
});
