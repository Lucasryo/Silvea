import { expect, it } from 'vitest';
import { anda, dataFalada, datas, falaRegra, impede, minutosDe, porJeito, porMes, type Regra } from './serie';

const SP = 'America/Sao_Paulo';
const toda = (dias: number[], mais: Partial<Regra> = {}): Regra => ({ dias, cada: 1, vezes: 4, ate: null, ...mais });

it('repete no mesmo dia da semana, a começar pelo escolhido', () => {
  expect(datas('2026-12-22', toda([2]))).toEqual(['2026-12-22', '2026-12-29', '2027-01-05', '2027-01-12']);
  expect(datas('2026-12-22', toda([2], { cada: 2, vezes: 3 }))).toEqual(['2026-12-22', '2027-01-05', '2027-01-19']);
});
it('dois dias na semana contam cada um como uma vez, e o dia que já passou na primeira semana não entra', () => {
  expect(datas('2026-12-23', toda([5, 1]))).toEqual(['2026-12-25', '2026-12-28', '2027-01-01', '2027-01-04']);
});
it('data pulada vai para o fim, e com fim marcado ela só some', () => {
  const fora = new Set(['2026-12-29']);
  expect(datas('2026-12-22', toda([2]), fora)).toEqual(['2026-12-22', '2027-01-05', '2027-01-12', '2027-01-19']);
  expect(datas('2026-12-22', toda([2], { ate: '2027-01-05' }), fora)).toEqual(['2026-12-22', '2027-01-05']);
});
it('nunca passa de sessenta, e sem dia não há data', () => {
  expect(datas('2026-12-22', toda([1, 2, 3, 4, 5], { vezes: 500 }))).toHaveLength(60);
  expect(datas('2026-12-22', toda([1, 2, 3, 4, 5], { ate: '2028-12-22' }))).toHaveLength(60);
  expect(datas('2026-12-22', toda([]))).toEqual([]);
});
it('fala a regra como a recepção fala', () => {
  expect(falaRegra(toda([4, 2]), 840)).toBe('toda terça e quinta às 14:00');
  expect(falaRegra(toda([6]), 540)).toBe('todo sábado às 09:00');
  expect(falaRegra(toda([1], { cada: 2 }), 540)).toBe('segunda às 09:00, a cada 2 semanas');
});
it('só o que o banco recusa pede escolha', () => {
  const p = { inicio: '', livre: false, motivo: null, perto: [] };
  expect([impede({ ...p, por_que: 'ocupado' }), impede({ ...p, por_que: 'bloqueado' }), impede({ ...p, por_que: 'fora_do_horario' }), impede(undefined)]).toEqual([true, true, false, false]);
});
it('agrupa por mês e fala a data', () => {
  const v = ['2026-12-22T17:00:00Z', '2026-12-29T17:00:00Z', '2027-01-05T17:00:00Z'].map((inicio) => ({ inicio }));
  expect(porMes(v, SP).map((m) => [m.mes, m.itens.length])).toEqual([['Dezembro', 2], ['Janeiro', 1]]);
  expect(dataFalada(v[0]!.inicio, SP)).toBe('ter, 22/12 às 14:00');
});
it('mudar um leva os outros a mesma distância, na hora do relógio', () => {
  const v = [{ id: 'a', inicio: '2026-12-22T17:00:00.000Z' }, { id: 'b', inicio: '2026-12-29T17:00:00.000Z' }];
  expect(anda(v, v[0]!.inicio, '2026-12-24T18:30:00.000Z', SP).map((x) => dataFalada(x.inicio, SP))).toEqual(['qui, 24/12 às 15:30', 'qui, 31/12 às 15:30']);
});
it('ao mudar a série, cada data é conferida com o próprio serviço e o próprio tempo', () => {
  const v = [
    { inicio: '2026-12-22T17:00:00Z', tipo: 'primeira', dur: 80 },
    { inicio: '2026-12-29T17:00:00Z', tipo: 'sessao', dur: 50 },
    { inicio: '2027-01-05T17:00:00Z', tipo: 'sessao', dur: 50 },
  ];
  expect(porJeito(v)).toEqual([
    { tipo_id: 'primeira', duracao_min: 80, inicios: [v[0]!.inicio] },
    { tipo_id: 'sessao', duracao_min: 50, inicios: [v[1]!.inicio, v[2]!.inicio] },
  ]);
  // A data trocada para antes da primeira continua sessão: a ordem não decide o serviço.
  expect(porJeito([v[0]!, { ...v[1]!, inicio: '2026-12-21T17:00:00Z' }])[1]).toEqual({ tipo_id: 'sessao', duracao_min: 50, inicios: ['2026-12-21T17:00:00Z'] });
});
it('uma sessão mais longa ou com aparelho vai à parte, e série toda igual é um pedido só', () => {
  const s = { tipo: 'sessao', dur: 50 };
  expect(porJeito([{ ...s, inicio: 'a' }, { ...s, inicio: 'b' }, { ...s, inicio: 'b' }])).toEqual([{ tipo_id: 'sessao', duracao_min: 50, inicios: ['a', 'b'] }]);
  expect(porJeito([{ ...s, inicio: 'a' }, { ...s, inicio: 'b', dur: 80 }, { ...s, inicio: 'c', aparelho: 'laser' }]).map((g) => [g.duracao_min, g.equipamento_id, g.inicios])).toEqual([[50, undefined, ['a']], [80, undefined, ['b']], [50, 'laser', ['c']]]);
  expect(minutosDe({ inicio: '2026-12-22T17:00:00Z', fim: '2026-12-22T18:20:00Z' })).toBe(80);
});
