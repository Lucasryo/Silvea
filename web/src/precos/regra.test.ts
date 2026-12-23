import { expect, it } from 'vitest';
import { SISTEMAS } from '../areas/sistemas';
import type { AreaId } from '../areas/tipos';
import type { Tipo } from '../salas/catalogo';
import { andou, porHora, previa, reajusta, sugeridos } from './regra';

const tipo = (m: Partial<Tipo>): Tipo => ({ id: 'a', nome: 'Consulta', ordem: 1, ativo: true, versao: 3, duracao_min: 40, cor: null, preparo: null, preco: 40_000, retorno_dias: null, online: false, por_video: false, profissionais: [], ...m });

it('cada profissão só sugere o que é dela, e nada que já existe', () => {
  for (const a of Object.keys(SISTEMAS) as AreaId[]) expect(sugeridos([a], []).length).toBeGreaterThan(3);
  expect(sugeridos(['odonto'], []).join()).not.toMatch(/Vacina|Castração|Peeling/);
  expect(sugeridos(['nutricao'], []).join()).not.toMatch(/Limpeza|Toxina|Vacina/);
  expect(sugeridos(['odonto'], [{ nome: ' restauracao ' }])).not.toContain('Restauração');
  expect(sugeridos(['fono', 'fisioterapia'], []).filter((n) => n === 'Atendimento em casa')).toHaveLength(1);
});
it('a hora rende o preço dividido pelo tempo', () => {
  expect(porHora(tipo({}))).toBe(60_000);
  expect(porHora(tipo({ preco: null }))).toBeNull();
  expect(porHora(tipo({ preco: 0 }))).toBeNull();
});
it('reajusta, arredonda e nunca anda para o lado contrário', () => {
  expect(reajusta(40_000, 650, 1)).toBe(42_600);
  expect(reajusta(40_000, 650, 500)).toBe(42_500);
  expect(reajusta(40_200, 100, 1000)).toBe(41_000);
  expect(reajusta(40_400, 10, 1000)).toBe(40_400);
  expect(reajusta(40_600, -10, 1000)).toBe(40_600);
  expect(reajusta(100, -10_000, 1)).toBe(0);
});
it('a prévia leva o preço de cada pessoa e deixa de fora o que não tem preço', () => {
  const v = previa([tipo({ profissionais: [{ id: 'm', duracao_min: null, preco: 50_000 }, { id: 'd', duracao_min: null, preco: null }] }), tipo({ id: 'b', preco: null }), tipo({ id: 'c', preco: 0 })],
    [{ id: 'p', nome: 'Curativo', preco: 8000, ativo: true, versao: 1 }, { id: 'q', nome: 'Velho', preco: 8000, ativo: false, versao: 1 }], 1000, 1);
  expect(v.atendimentos).toEqual([{ id: 'a', versao: 3, nome: 'Consulta', de: 40_000, para: 44_000, pessoas: [{ id: 'm', de: 50_000, para: 55_000 }] }]);
  expect(v.procedimentos.map((m) => m.para)).toEqual([8800]);
  expect(andou(v.procedimentos[0]!)).toBe(true);
  expect(andou({ ...v.procedimentos[0]!, para: 8000 })).toBe(false);
});
