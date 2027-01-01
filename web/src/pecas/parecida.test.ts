import { expect, it } from 'vitest';
import { distingue, mascara, mesmo, type Parecida } from './parecida';

it('diz o que as duas fichas têm igual', () => {
  expect(mesmo(['telefone'])).toBe('Mesmo telefone');
  expect(mesmo(['cpf', 'telefone', 'nascimento'])).toBe('Mesmo CPF, telefone e nascimento');
  expect(mesmo([])).toBe('');
  expect(mesmo(['nome'])).toBe('Só o nome é parecido');
});

it('mostra o que distingue uma pessoa da outra, e o telefone só para reconhecer', () => {
  const p = (x: Partial<Parecida>): Parecida => ({ id: 'a', nome: 'Nair Coelho', nascimento: null, telefone: null, por: ['nome'], ...x }) as Parecida;
  expect(mascara('11900004321')).toBe('(11) •••• 4321');
  expect(mascara('+55 (11) 90000-4321')).toBe('(11) •••• 4321');
  expect(distingue(p({ nascimento: '1968-03-14', telefone: '11900004321', ultima_visita: '2026-12-01' })).join('; ')).toMatch(/^nascimento 14.*; \(11\) •••• 4321; última visita em 01\/12\/2026$/);
  expect(distingue(p({}))).toEqual(['sem nascimento na ficha', 'sem telefone na ficha']);
  expect(distingue(p({ ultima_visita: null })).at(-1)).toBe('nunca veio');
});
