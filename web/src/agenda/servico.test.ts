import { expect, test } from 'vitest';
import type { Profissional, TipoAtendimento } from '../nucleo/tipos';
import { acha, agrupa, depoisDaPrimeira, dizPreco, ehPrimeira, opcoes, paga, tipoDeSaida, type Precos } from './servico';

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

test('primeira conversa, primeira consulta e avaliação são de quem chega; reavaliação não é', () => {
  expect(['Primeira conversa', 'Primeira consulta', 'Consulta, primeira vez', 'Avaliação', 'Avaliação inicial'].map(ehPrimeira)).toEqual([true, true, true, true, true]);
  expect(['Sessão', 'Retorno', 'Reavaliação', 'Avaliação física', 'Consulta', ''].map(ehPrimeira)).toEqual([false, false, false, false, false, false]);
});
test('quem já teve a primeira conversa abre com a sessão, e quem é novo com a primeira', () => {
  const faz = [tipo('p', 'Primeira conversa'), tipo('s', 'Sessão'), tipo('v', 'Sessão por vídeo')];
  const quem = (ultima_visita: string | null, ...tipos: string[]) => ({ ultima_visita, proximos: tipos.map((tipo_id) => ({ tipo_id })) });
  expect(tipoDeSaida(faz, undefined)).toBe('p');
  expect(tipoDeSaida(faz, quem(null))).toBe('p');
  expect(tipoDeSaida(faz, quem('2026-12-20'))).toBe('s');
  // A primeira já está marcada: a próxima é sessão, mesmo antes de acontecer.
  expect(tipoDeSaida(faz, quem(null, 'p'))).toBe('s');
  expect(tipoDeSaida(faz, quem(null, 's'))).toBe('p');
  // Quem só faz a primeira continua com ela, e clínica sem primeira vez não muda nada.
  expect(tipoDeSaida(faz.slice(0, 1), quem('2026-12-20'))).toBe('p');
  expect(tipoDeSaida([tipo('c', 'Consulta'), tipo('r', 'Retorno')], quem('2026-12-20'))).toBe('c');
  expect(tipoDeSaida([], quem('2026-12-20'))).toBe('');
});
test('o que vem depois da primeira é da mesma especialidade, quando há', () => {
  const faz = [tipo('a', 'Avaliação', 'Fisioterapia'), tipo('o', 'Sessão de fono', 'Fonoaudiologia'), tipo('f', 'Sessão de fisioterapia', 'Fisioterapia')];
  expect(depoisDaPrimeira(faz, 'a')?.id).toBe('f');
  expect(depoisDaPrimeira(faz.slice(0, 2), 'a')).toBeUndefined();
  expect(depoisDaPrimeira([...faz.slice(0, 2), tipo('r', 'Retorno')], 'a')?.id).toBe('r');
  expect(depoisDaPrimeira(faz.slice(0, 1), 'a')).toBeUndefined();
});
/** As listas de verdade das clínicas de exemplo, na ordem delas: `banco/exemplo-areas.sql` e `banco/exemplo.sql`. */
const ALVA = ['Avaliação', 'Aplicação', 'Cuidado da pele', 'Podologia', 'Retorno'].map((n) => tipo(n, n));
const AROEIRA = ['Avaliação', 'Limpeza', 'Restauração', 'Canal', 'Implante', 'Retorno'].map((n) => tipo(n, n));
test('na estética e no dentista, quem volta não abre com aplicação nem limpeza', () => {
  const volta = { ultima_visita: '2026-12-20', proximos: [] };
  for (const casa of [ALVA, AROEIRA]) {
    expect(tipoDeSaida(casa, volta)).toBe('Retorno');
    expect(depoisDaPrimeira(casa, 'Avaliação')?.id).toBe('Retorno');
    // Sem sessão nem retorno na lista, nada muda: fica o primeiro, e a série segue igual.
    const sem = casa.filter((t) => t.nome !== 'Retorno');
    expect(tipoDeSaida(sem, volta)).toBe('Avaliação');
    expect(depoisDaPrimeira(sem, 'Avaliação')).toBeUndefined();
  }
});
