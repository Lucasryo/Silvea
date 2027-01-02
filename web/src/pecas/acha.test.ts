import { expect, test } from 'vitest';
import { aoSair, daParaCriar, reabre, separa, type Busca } from './acha';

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
test('o número de quem ligou vai para o telefone da ficha nova, e não para o nome', () => {
  const v = '11 98123-4567';
  expect(separa(v)).toEqual({ nome: '', telefone: v, cpf: '' });
  expect(separa('+351 912 345 678')).toEqual({ nome: '', telefone: '+351 912 345 678', cpf: '' });
  expect(separa('529.982.247-25')).toEqual({ nome: '', telefone: '', cpf: '529.982.247-25' });
  expect(separa(' Sofia Prado ')).toEqual({ nome: 'Sofia Prado', telefone: '', cpf: '' });
  expect(separa('Ana 2')).toEqual({ nome: 'Ana 2', telefone: '', cpf: '' });
  expect(aoSair({ ...nova, texto: v, buscou: v }, false)).toEqual({ fala: 'Ninguém com esse número ainda.', botao: 'Criar a ficha', faz: 'cria' });
});
test('nome e telefone escritos juntos vão cada um para o seu campo, e "seu" e "dona" não são nome', () => {
  expect(separa('Evaldo Guimarães, 11 98888-7777')).toEqual({ nome: 'Evaldo Guimarães', telefone: '11 98888-7777', cpf: '' });
  expect(separa('seu Bruno Xavier')).toEqual({ nome: 'Bruno Xavier', telefone: '', cpf: '' });
  expect(separa('Dona Nair (11) 98888-7777')).toEqual({ nome: 'Nair', telefone: '(11) 98888-7777', cpf: '' });
  for (const nome of ['Donato Reis', 'Seulange Dias', 'Dona']) expect(separa(nome).nome).toBe(nome);
});
test('número pela metade não cria ficha', () => {
  expect(daParaCriar({ ...nova, texto: '9812', buscou: '9812' })).toBe(false);
  expect(aoSair({ ...nova, texto: '9812', buscou: '9812' }, false)?.botao).toBeUndefined();
});
test('data de nascimento procura, e nunca vira o nome nem o telefone de uma ficha nova', () => {
  const data = { ...nova, texto: '14/03/1980', buscou: '14/03/1980' };
  expect(daParaCriar(data)).toBe(false);
  expect(aoSair(data, false)).toEqual({ fala: 'Ninguém nasceu nesse dia. Confira, ou procure pelo nome.' });
  expect(separa('14-03-80')).toEqual({ nome: '', telefone: '', cpf: '' });
  expect(daParaCriar({ ...nova, texto: '11 98765-4321', buscou: '11 98765-4321' })).toBe(true);
});
