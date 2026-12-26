import { expect, it } from 'vitest';
import { anda, areasDaCasa, casa, emOrdem, leDias, leDuracao, noFim, type Coisa } from './catalogo';

const l = (...ordens: number[]): Coisa[] => ordens.map((ordem, i) => ({ id: 'abcdef'[i]!, nome: 'abcdef'[i]!, ordem, ativo: true, versao: 1 }));
const fica = (v: Coisa[], id: string, para: number): string => {
  const m = new Map(anda(v, id, para).map((x) => [x.id, x.ordem]));
  return emOrdem(v.map((x) => ({ ...x, ordem: m.get(x.id) ?? x.ordem }))).map((x) => x.id).join('');
};
it('com espaço entre os vizinhos, só a ficha que andou muda', () => {
  expect(anda(l(10, 20, 30), 'c', 1)).toEqual([{ id: 'c', ordem: 15 }]);
  expect(anda(l(10, 20, 30), 'a', 2)).toEqual([{ id: 'a', ordem: 40 }]);
  expect(anda(l(10, 20, 30), 'c', 0)).toEqual([{ id: 'c', ordem: 0 }]);
});
it('sem espaço, numera de dez em dez e a ordem pedida sai certa', () => {
  expect(fica(l(1, 2, 3, 4), 'd', 1)).toBe('adbc');
  expect(fica(l(0, 0, 0), 'a', 1)).toBe('bac');
  expect(fica(l(1, 2, 3), 'a', 9)).toBe('bca');
});
it('parar no mesmo lugar não grava nada', () => {
  expect(anda(l(1, 2), 'b', 1)).toEqual([]);
  expect(anda(l(1, 2), 'x', 0)).toEqual([]);
  expect(noFim(l(1, 40))).toBe(50);
  expect(noFim([])).toBe(10);
});
it('lê a duração do jeito que se fala', () => {
  expect(['45', '45 min', '1h30', '1 h 30', '2h', '90'].map(leDuracao)).toEqual([45, 45, 90, 90, 120, 90]);
  expect(['', '3', '13h', 'meia hora', '-20'].map(leDuracao)).toEqual([null, null, null, null, null]);
});
it('retorno vazio é não volta, e texto torto é recusado', () => {
  expect(['', '30', '15 dias', '0', 'um mês'].map(leDias)).toEqual([null, 30, 15, undefined, undefined]);
});
it('as especialidades da casa vêm da equipe e dos serviços, uma vez cada', () => {
  expect(areasDaCasa([{ especialidades: ['Clínica médica', 'Cardiologia'] }, {}], [{ especialidade: 'cardiologia' }, { especialidade: 'Gastroenterologia' }, { especialidade: null }])).toEqual(['Cardiologia', 'Clínica médica', 'Gastroenterologia']);
  expect(casa({ nome: 'Consulta de estômago', especialidade: 'Gastroenterologia' }, ' gastro')).toBe(true);
  expect(casa({ nome: 'Consulta' }, 'gastro')).toBe(false);
});
