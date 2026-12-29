import { expect, it } from 'vitest';
import { dizEmBranco, dizParte, partes, quantos, troca, type Importacao } from './regra';

it('um campo tem um dono só', () => {
  expect(troca(['nome', 'cpf', null], 2, 'cpf')).toEqual(['nome', null, 'cpf']);
  expect(troca(['nome', 'cpf', null], 1, null)).toEqual(['nome', null, null]);
});
it('a barra só mostra o que existe, na ordem de olhar', () => {
  expect(partes({ contas: { erro: 2, nova: 10, com_aviso: 3 } } as Importacao)).toEqual([{ v: 'nova', n: 10 }, { v: 'erro', n: 2 }]);
  expect([quantos(1, 'agenda'), quantos(2, 'pacientes')]).toEqual(['1 horário', '2 pacientes']);
});
it('uma linha só fala no singular', () => {
  expect([dizParte('repete', 1), dizParte('repete', 2), dizParte('nova', 1), dizParte('voltou', 1)]).toEqual(['1 já estava aqui', '2 já estavam aqui', '1 vai entrar', '1 saiu']);
  expect(dizEmBranco(1)).toMatch(/^1 linha tem/);
  expect(dizEmBranco(3)).toMatch(/^3 linhas têm/);
});
