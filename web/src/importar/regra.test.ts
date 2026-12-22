import { expect, it } from 'vitest';
import { partes, quantos, troca, type Importacao } from './regra';

it('um campo tem um dono só', () => {
  expect(troca(['nome', 'cpf', null], 2, 'cpf')).toEqual(['nome', null, 'cpf']);
  expect(troca(['nome', 'cpf', null], 1, null)).toEqual(['nome', null, null]);
});
it('a barra só mostra o que existe, na ordem de olhar', () => {
  expect(partes({ contas: { erro: 2, nova: 10, com_aviso: 3 } } as Importacao)).toEqual([{ v: 'nova', n: 10 }, { v: 'erro', n: 2 }]);
  expect([quantos(1, 'agenda'), quantos(2, 'pacientes')]).toEqual(['1 horário', '2 pacientes']);
});
