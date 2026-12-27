import { expect, test } from 'vitest';
import { aoSair, daParaCriar, reabre, type Busca } from './acha';

const nova: Busca = { texto: 'Sofia Prado', buscou: 'Sofia Prado', achou: 0, pego: false, cria: true };

test('voltar ao campo com um nome novo mostra de novo a lista, que é onde está Criar a ficha', () => {
  expect(reabre(nova)).toBe(true);
  expect(reabre({ ...nova, achou: 3 })).toBe(true);
  expect(reabre({ ...nova, pego: true })).toBe(false);
  expect(reabre({ ...nova, texto: '' })).toBe(false);
  expect(reabre({ ...nova, buscou: '' })).toBe(false);
});
test('ao sair sem escolher, a frase só fala do que está na tela', () => {
  expect(aoSair(nova, false)).toEqual({ fala: 'Sofia Prado ainda não tem ficha.', botao: 'Criar a ficha', faz: 'cria' });
  expect(aoSair({ ...nova, achou: 2 }, false)).toEqual({ fala: 'Ninguém escolhido ainda.', botao: 'Ver a lista', faz: 'abre' });
  expect(aoSair({ ...nova, pego: true }, false)).toBeNull();
  expect(aoSair({ ...nova, texto: ' ' }, false)).toBeNull();
});
test('quem não pode criar ficha não recebe esse botão', () => {
  expect(daParaCriar({ ...nova, cria: false })).toBe(false);
  expect(aoSair({ ...nova, cria: false }, true)).toEqual({ fala: 'Nenhum animal com esse nome. Confira como está escrito.' });
  expect(daParaCriar({ ...nova, texto: 'So', buscou: 'So' })).toBe(false);
});
test('enquanto o nome inteiro não foi procurado, não oferece criar a metade dele', () => {
  const metade = { ...nova, buscou: 'Sofia' };
  expect(daParaCriar(metade)).toBe(false);
  expect(aoSair(metade, false)?.botao).toBeUndefined();
  expect(daParaCriar({ ...nova, texto: 'Sofia Prado ' })).toBe(true);
});
