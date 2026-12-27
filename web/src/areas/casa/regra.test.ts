import { describe, expect, it } from 'vitest';
import { andamento, dizDias, dizItem, leItem, semana, type Programa } from './regra';
import { EM_CASA } from './profissoes';

it('programa que começa hoje não é zero de zero', () => {
  const r = (esperados_7d: number, feitos_7d = 0): Programa['resumo'] => ({ feitos_7d, esperados_7d, ultimo_em: null, dor_media_7d: null, humor_media_7d: null });
  expect(andamento({ de: '2026-12-21', resumo: r(0) }, '2026-12-21')).toBe('Começa hoje');
  expect(andamento({ de: '2026-12-24', resumo: r(0) }, '2026-12-21')).toBe('Começa em 24/12');
  expect(andamento({ de: '2026-12-01', resumo: r(7, 3) }, '2026-12-21')).toBe('3 de 7 em sete dias');
});
describe('uma linha vira um item', () => {
  it('lê quantas, quando e o que perguntar', () => {
    expect(leItem('elevar a perna 3x12, 2x ao dia, seg qua e sex, dor?')).toEqual({ tipo: 'fazer', nome: 'Elevar a perna', como: null, quantas: '3 vezes de 12', dias: [1, 3, 5], vezes_por_dia: 2, pergunta: 'dor' });
    expect(leItem('Alongar 3x30s de segunda a sexta')).toMatchObject({ nome: 'Alongar', quantas: '3 vezes de 30 segundos', dias: [1, 2, 3, 4, 5] });
    expect(leItem('Dar o remédio de 8 em 8 horas: junto da comida')).toMatchObject({ nome: 'Dar o remédio', vezes_por_dia: 3, como: 'junto da comida' });
    expect(leItem('Caminhar 30 min no fim de semana')).toMatchObject({ nome: 'Caminhar', quantas: '30 minutos', dias: [0, 6] });
    expect(leItem('Anotar o que comeu todo dia')).toMatchObject({ tipo: 'registrar', nome: 'Anotar o que comeu', dias: [] });
  });
  it('não inventa: palavra parecida com dia fica no nome', () => {
    expect(leItem('Ter paciência com a fome')).toMatchObject({ nome: 'Ter paciência com a fome', dias: [] });
    expect(leItem('Segurar a bola')).toMatchObject({ nome: 'Segurar a bola', dias: [] });
    expect(leItem('Subir 2 degraus')).toMatchObject({ nome: 'Subir 2 degraus', quantas: null });
  });
  it('todo ponto de partida é lido e tem nome', () => {
    for (const a of Object.values(EM_CASA)) for (const l of a.prontos) expect(leItem(l).nome.length, l).toBeGreaterThan(3);
  });
});
it('diz os dias como se fala', () => {
  expect([dizDias([]), dizDias([1, 2, 3, 4, 5]), dizDias([5, 1, 3]), dizDias([6, 0]), dizDias([2])]).toEqual(['todo dia', 'segunda a sexta', 'seg, qua e sex', 'no fim de semana', 'terça']);
  expect(dizItem(leItem('Alongar 3x30s, 2x ao dia'))).toBe('3 vezes de 30 segundos, 2 vezes ao dia, todo dia');
});
it('dia em que não cabia não vira falta', () => {
  const i = { ...leItem('Alongar, seg'), id: 'a' };
  const p = { de: '2026-12-15', ate: null, itens: [i] } as unknown as Programa;
  const r = semana(p, [{ id: 'r', item_id: 'a', item: 'Alongar', pergunta: null, dia: '2026-12-21', quando: '', vez: 1, nota: 4, texto: null }], ['2026-12-14', '2026-12-20', '2026-12-21']);
  expect(r[0]!.casas.map((c) => [c.feitas, c.cabem, c.nota])).toEqual([[0, 0, null], [0, 0, null], [1, 1, 4]]);
});
it('o exemplo dos campos é da profissão: só quem trata dor fala em dor', () => {
  for (const [a, e] of Object.entries(EM_CASA)) {
    expect(e.exemplo.quantas && e.exemplo.recado, a).toBeTruthy();
    if (a !== 'fisioterapia') expect(e.exemplo.recado, a).not.toMatch(/\bdo(?:er|r)\b/i);
  }
  expect(EM_CASA.psicologia!.exemplo.quantas).not.toMatch(/vezes de/);
});
