import { expect, it } from 'vitest';
import { mesmo } from './parecida';

it('diz o que as duas fichas têm igual', () => {
  expect(mesmo(['telefone'])).toBe('Mesmo telefone');
  expect(mesmo(['cpf', 'telefone', 'nascimento'])).toBe('Mesmo CPF, telefone e nascimento');
  expect(mesmo([])).toBe('');
});
