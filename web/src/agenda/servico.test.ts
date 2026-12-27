import { expect, test } from 'vitest';
import type { Profissional, TipoAtendimento } from '../nucleo/tipos';
import { acha, agrupa, deQuemAtende, dizPreco, opcoes, paga, type Precos } from './servico';

const tipo = (id: string, nome: string, especialidade: string | null = null): TipoAtendimento => ({ id, nome, duracao_min: 30, cor: null, especialidade });
const prof = (id: string, curto: string, tipos: string[]): Profissional => ({ id, nome: curto, curto, sala_id: null, cor: null, tipos: tipos.map((t) => ({ id: t, duracao_min: 40 })) }) as unknown as Profissional;
const V = opcoes(
  [prof('m', 'Dra. Marina', ['c', 'g']), prof('d', 'Dr. Davi', ['c', 'g', 'k'])],
  [tipo('c', 'Consulta'), tipo('g', 'Consulta de gastro', 'Gastroenterologia'), tipo('k', 'Eletrocardiograma', 'Cardiologia'), tipo('x', 'Ninguém faz')],
);
const nomes = (v: { tipo: string; prof: string }[]): string => v.map((o) => o.tipo + o.prof).join(' ');

test('vazio mostra só o que a pessoa escolhida faz; escrito, procura em todo mundo com ela na frente', () => {
  expect(nomes(acha(V, '', 'm'))).toBe('cm gm');
  expect(nomes(acha(V, 'gástro', 'd'))).toBe('gd gm');
  expect(nomes(acha(V, 'consulta gastro', 'm'))).toBe('gm gd');
  expect(nomes(acha(V, 'cardio', 'm'))).toBe('kd');
  expect(nomes(acha(V, 'marina gastro', 'd'))).toBe('gm');
  expect(nomes(acha(V, '', ''))).toBe('cm gm kd');
});
test('junta por especialidade e deixa o que não tem nenhuma por último', () => {
  expect(agrupa(acha(V, '', 'd')).map((g) => g.area)).toEqual(['', 'Gastroenterologia', 'Cardiologia']);
});
test('o preço é o da pessoa e de quem paga, e sem preço não é de graça', () => {
  const p: Precos = { convenio: null, itens: [
    { tipo_id: 'g', preco: 45_000, nao_paga: false, combinado: false, pessoas: { d: 52_000 } },
    { tipo_id: 'c', preco: 0, nao_paga: false, combinado: false, pessoas: {} },
    { tipo_id: 'k', preco: null, nao_paga: false, combinado: false, pessoas: {} },
  ] };
  const limpo = (t: string): string => t.replace(/\s/g, ' ');
  expect(limpo(dizPreco(p, 'g', 'm'))).toBe('R$ 450');
  expect(limpo(dizPreco(p, 'g', 'd'))).toBe('R$ 520');
  expect(limpo(dizPreco(p, 'g', ''))).toBe('a partir de R$ 450');
  expect(dizPreco(p, 'c', 'm')).toBe('sem custo');
  expect(dizPreco(p, 'k', 'd')).toBe('');
  expect(dizPreco({ ...p, convenio: 'Cedro' }, 'k', 'd')).toBe('sem preço combinado');
  expect(dizPreco({ convenio: 'Cedro', itens: [{ ...p.itens[0]!, preco: null, nao_paga: true, pessoas: {} }] }, 'g', 'd')).toBe('o convênio não paga');
  expect(dizPreco(null, 'g', 'd')).toBe('');
});
test('particular desta vez não é o mesmo que valer a ficha', () => {
  const cedro = { id: 'cedro', nome: 'Cedro' };
  expect(paga(undefined, cedro)).toEqual({});
  expect(paga('cedro', cedro)).toEqual({});
  expect(paga(null, cedro)).toEqual({ particular: true });
  expect(paga('outro', cedro)).toEqual({ convenio_id: 'outro' });
  expect(paga(null, null)).toEqual({});
  expect(paga(null, { id: null, nome: 'Plano sem cadastro' })).toEqual({ particular: true });
  expect(paga(null, undefined)).toEqual({ particular: true });
});
test('de quem atende vem só o que a pessoa faz, na ordem da clínica, e o por vídeo depois', () => {
  const clinica = [{ ...tipo('v', 'Por vídeo'), por_video: true }, tipo('c', 'Consulta'), tipo('s', 'Sessão'), tipo('r', 'Retorno')];
  expect(deQuemAtende(prof('m', 'Dra. Marina', ['r', 'v', 'c']), clinica)).toEqual(['c', 'r', 'v']);
  expect(deQuemAtende(undefined, clinica)).toEqual([]);
});
