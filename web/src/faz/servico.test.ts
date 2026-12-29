import { expect, test } from 'vitest';
import { servicosDa, type Servico } from './servico';

const GERAL: Servico[] = [
  { id: 'c', nome: 'Consulta' },
  { id: 'r', nome: 'Retorno' },
  { id: 'g', nome: 'Consulta de gastro', especialidade: 'Gastroenterologia' },
  { id: 'e', nome: 'Endoscopia', especialidade: 'Gastroenterologia' },
  { id: 'k', nome: 'Primeira vez com o coração', especialidade: 'Cardiologia' },
];
const ids = (v: Servico[]): string => v.map((x) => x.id).join(' ');

test('a especialidade dita vale mais que a palavra comum', () => {
  expect(ids(servicosDa('marca uma consulta de gastro com o Davi', GERAL, 'c', 'gastro'))).toBe('g');
  expect(ids(servicosDa('marca a Nair com o gastro', GERAL, undefined, 'gastro'))).toBe('g e');
  expect(ids(servicosDa('marca consulta de cardiologista', GERAL, 'c', 'cardiologista'))).toBe('k');
});
test('serviço dito pelo nome inteiro é ele, e só ele', () => {
  expect(ids(servicosDa('marca consulta para a Nair', GERAL, 'c'))).toBe('c');
  expect(ids(servicosDa('marca endoscopia de gastro', GERAL, 'e', 'gastro'))).toBe('e');
});
test('consulta, onde só há consultas com sobrenome, é dúvida', () => {
  const duas = [{ id: 'g', nome: 'Consulta de gastro' }, { id: 'k', nome: 'Consulta de cardio' }, { id: 'x', nome: 'Curativo' }];
  expect(ids(servicosDa('marca uma consulta para a Nair', duas))).toBe('g k');
  expect(ids(servicosDa('marca a Nair amanhã', duas))).toBe('');
  expect(ids(servicosDa('marca consulta', duas, 'outro'))).toBe('');
});
test('fono, dito pela metade, é a sessão de fonoaudiologia, e não a avaliação', () => {
  const reab = ['Avaliação', 'Sessão de fisioterapia', 'Sessão de fonoaudiologia', 'Sessão de terapia ocupacional'].map((nome, i) => ({ id: `${i}`, nome }));
  expect(ids(servicosDa('marcar Lorenzo amanhã 10h fono com Nara', reab, undefined, 'fono'))).toBe('2');
  expect(ids(servicosDa('marcar Lorenzo amanhã 10h fisio', reab, undefined, 'fisio'))).toBe('1');
});
