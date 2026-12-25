import { describe, expect, it } from 'vitest';
import type { PlanoCurto } from '../nutricao/tipos';
import type { Avaliacao, Ficha, Tratamento } from '../tipos';
import { SISTEMAS } from '../sistemas';
import { doPlano, fichasDela, naVez, resumoDaFicha } from './regra';

const plano = (id: string, situacao: PlanoCurto['situacao']): PlanoCurto => ({ id, nome: id, situacao, de: null, ate: null, kcal: null, por: null, versao: 1 });
const ficha = { nome: 'Medidas', partes: [{ nome: '', campos: [{ id: 'peso', nome: 'Peso', unidade: 'kg', casas: 1 }] }], contas: [], linhas: ['peso'] } as unknown as Ficha;
const av = (peso?: number): Avaliacao => ({ valores: peso === undefined ? {} : { peso }, contas: {} }) as unknown as Avaliacao;

it('a consulta abre o rascunho antes do plano que vale', () => {
  expect(doPlano([plano('a', 'encerrado'), plano('b', 'valendo'), plano('c', 'rascunho')])?.id).toBe('c');
  expect(doPlano([plano('a', 'encerrado'), plano('b', 'valendo')])?.id).toBe('b');
  expect(doPlano([plano('a', 'encerrado')])?.id).toBe('a');
  expect(doPlano([])).toBeUndefined();
});
it('a sessão de hoje conta uma vez só, e nunca passa do total', () => {
  const t = (feitas: number, sessoes: unknown[] = []): Tratamento => ({ total: 10, feitas, sessoes }) as unknown as Tratamento;
  expect(naVez(t(4), 'x')).toBe(5);
  expect(naVez(t(5, [{ atendimento_id: 'x', como: 'feita' }]), 'x')).toBe(5);
  expect(naVez(t(10), 'x')).toBe(10);
});
it('a medida vem com o quanto mudou, e sem número fica o nome da ficha', () => {
  expect(resumoDaFicha(ficha, av(62.4), av(63.6))).toBe('62,4 kg, menos 1,2');
  expect(resumoDaFicha(ficha, av(62.4), av(62.4))).toBe('62,4 kg');
  expect(resumoDaFicha(ficha, av(62.4))).toBe('62,4 kg');
  expect(resumoDaFicha(ficha, av())).toBe('Medidas');
  const escore = { nome: 'Sinais', partes: [{ nome: '', campos: [{ id: 'escore', nome: 'Escore corporal', curto: 'Escore', unidade: null, casas: 0 }] }], contas: [], linhas: ['peso', 'escore'] } as unknown as Ficha;
  expect(resumoDaFicha(escore, { valores: { escore: 7 }, contas: {} } as unknown as Avaliacao)).toBe('Escore 7');
});

describe('as medidas ao lado do texto', () => {
  it('são só da profissão de quem atende, mesmo na casa que tem várias', () => {
    const casa = [{ id: 'dor_e_movimento' }, { id: 'fala_e_degluticao' }, { id: 'atividades_do_dia' }];
    expect(fichasDela(SISTEMAS.fono.partes, casa)).toEqual([{ id: 'fala_e_degluticao' }]);
    expect(fichasDela(SISTEMAS.fisioterapia.partes, casa)).toEqual([{ id: 'dor_e_movimento' }]);
  });
});
