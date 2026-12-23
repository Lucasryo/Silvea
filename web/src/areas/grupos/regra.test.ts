import { describe, expect, it } from 'vitest';
import type { Ficha } from '../tipos';
import { daRegua, dizAvisos, dizPlano, eixo, emPartes, encurta, fila, leKcal, linhas, naRegua, passoDe, redondo, tabua } from './regra';
import type { Pessoa } from './tipos';

const FUSO = 'America/Sao_Paulo';
const p = (nome: string, x: Partial<Pessoa> = {}): Pessoa => ({ paciente: { id: nome, nome, nascimento: null }, entrou_em: '2026-11-01T12:00:00Z', ultima_avaliacao: { quando: '2026-11-20T12:00:00Z', peso: 70 }, plano: null, rascunho: null, ...x });
const vale = { id: 'v', situacao: 'valendo', kcal: 1850 } as const;

describe('o que falta para cada um', () => {
  it('anda da medida ao plano valendo', () => {
    expect(passoDe(p('a', { ultima_avaliacao: null }))).toBe('medir');
    expect(passoDe(p('a'))).toBe('plano');
    expect(passoDe(p('a', { plano: { id: 'r', situacao: 'rascunho', kcal: null }, rascunho: { id: 'r', kcal: null } }))).toBe('valer');
    expect(passoDe(p('a', { plano: vale }))).toBe('dia');
    expect(passoDe(p('a', { plano: vale, rascunho: { id: 'r', kcal: 1700 } }))).toBe('valer');
  });
  it('diz o plano por extenso', () => {
    expect(dizPlano(p('a'))).toBe('Sem plano');
    expect(dizPlano(p('a', { plano: vale }))).toBe('Plano valendo, 1.850 kcal');
    expect(dizPlano(p('a', { plano: vale, rascunho: { id: 'r', kcal: 1700 } }))).toBe('Plano valendo, 1.850 kcal. Outro em rascunho');
    expect(dizPlano(p('a', { rascunho: { id: 'r', kcal: null } }))).toBe('Rascunho');
  });
  it('em cada passo, a medida mais antiga primeiro', () => {
    const t = tabua([p('b'), p('a', { ultima_avaliacao: { quando: '2026-12-01T12:00:00Z', peso: 1 } }), p('c', { ultima_avaliacao: null })]);
    expect(t.plano.map((x) => x.paciente.id)).toEqual(['b', 'a']);
    expect(t.medir).toHaveLength(1);
  });
});
describe('dia de avaliação', () => {
  it('quem foi medido hoje sai, no fuso da clínica, e quem não veio vai para o fim', () => {
    const l = [p('a', { ultima_avaliacao: null }), p('b'), p('c', { ultima_avaliacao: { quando: '2026-12-22T01:30:00Z', peso: 60 } })];
    const r = fila(l, '2026-12-21', FUSO, ['a']);
    expect(r.faltam.map((x) => x.paciente.id)).toEqual(['b', 'a']);
    expect(r.feitas.map((x) => x.paciente.id)).toEqual(['c']);
  });
  it('a ficha fica só com o que se mede', () => {
    const c = (id: string): Ficha['partes'][number]['campos'][number] => ({ id, nome: id, curto: id, tipo: 'numero', unidade: null, min: null, max: null, casas: 1, opcoes: [], ajuda: null });
    const f: Ficha = { id: 'antropometria', area: 'nutricao', nome: 'x', texto: '', partes: [{ nome: 'A', campos: [c('peso'), c('altura')] }, { nome: 'B', campos: [c('coxa')] }], contas: [], linhas: [] };
    expect(encurta(f, ['peso']).partes).toEqual([{ nome: 'A', campos: [c('peso')] }]);
    expect(encurta(f, []).partes).toHaveLength(2);
    expect(encurta(f, ['saiu']).partes).toHaveLength(2);
  });
});
describe('plano para a turma', () => {
  it('a régua serve a todos e volta no mesmo lugar', () => {
    const e = eixo([1450, null, 2610]);
    expect(e).toMatchObject({ de: 1100, ate: 3000 });
    expect(e.marcas.every((m) => m >= e.de && m <= e.ate)).toBe(true);
    expect(daRegua(e, naRegua(e, 2000) / 100)).toBe(2000);
    expect(daRegua(e, -1)).toBe(1100);
    expect(redondo(1874)).toBe(1850);
    expect(redondo(100)).toBe(500);
    expect(eixo([]).marcas.length).toBeGreaterThan(2);
  });
  it('quem já tem rascunho começa de fora, a não ser que tenha sido escolhido', () => {
    let n = 0;
    const l = [p('b', { rascunho: { id: 'r', kcal: 1 } }), p('a')];
    const m = [{ paciente: { id: 'a', nome: 'a' }, quando: null, kcal: 1873.6, repouso: 1500, falta: null }];
    const r = linhas(l, m, null, () => String(++n));
    expect(r.map((x) => [x.paciente.id, x.dentro, x.kcal])).toEqual([['a', true, 1874], ['b', false, null]]);
    expect(linhas(l, m, ['b'], () => 'x').map((x) => x.dentro)).toEqual([false, true]);
    // Sem medida para a conta, ou com plano valendo, a pessoa não entra sozinha.
    expect(linhas([p('c'), p('d', { plano: vale })], [{ ...m[0]!, paciente: { id: 'd', nome: 'd' } }], null, () => 'x').map((x) => x.dentro)).toEqual([false, false]);
  });
  it('lê a energia com ponto de milhar', () => {
    expect(['2.100', '1850', '1.850,7', '90', '', 'igual'].map(leKcal)).toEqual([2100, 1850, 1850, 500, null, null]);
  });
  it('manda de sessenta em sessenta', () => {
    expect(emPartes(Array.from({ length: 130 }, (_, i) => i)).map((x) => x.length)).toEqual([60, 60, 10]);
    expect(emPartes([])).toEqual([]);
  });
  it('junta os avisos por alergia', () => {
    expect(dizAvisos([{ alimento: 'Leite, de vaca', alergia: 'leite' }, { alimento: 'Queijo, minas', alergia: 'leite' }, { alimento: 'Leite, de vaca', alergia: 'leite' }])).toBe('Alergia a leite: tem leite, queijo');
  });
});
