import { expect, it } from 'vitest';
import type { Aplicacao, Ponto } from '../tipos';
import { comLote, emTexto, jeitoDe, semLote, somas } from './regra';
const p = (id: string, produto: string, quantidade: number, unidade: 'U' | 'ml' = 'U'): Ponto => ({ id, x: 0.5, y: 0.5, produto, lote: 'A1', validade: '2027-01-01', quantidade, unidade, plano: null, nota: null });
const l = [p('1', 'Toxina', 4), p('2', 'toxina', 2.5), p('3', 'Ácido', 0.1, 'ml'), p('4', 'Ácido', 0.2, 'ml')];
it('soma por produto e unidade, sem resto de conta', () => {
  expect(somas(l)).toEqual([{ produto: 'Toxina', unidade: 'U', total: 6.5, n: 2 }, { produto: 'Ácido', unidade: 'ml', total: 0.3, n: 2 }]);
  expect(jeitoDe(somas(l), l[3]!)).toBe(1);
});
it('repetir não leva o lote do frasco de antes', () => {
  let n = 0;
  const r = semLote({ pontos: l } as Aplicacao, () => `n${n++}`);
  expect(r.map((x) => [x.id, x.lote, x.validade])).toEqual([['n0', null, null], ['n1', null, null], ['n2', null, null], ['n3', null, null]]);
  expect(comLote(r, 'TOXINA', 'B7', '2027-05-01').filter((x) => x.lote === 'B7')).toHaveLength(2);
});
it('vira uma linha para a evolução', () => {
  expect(emTexto(l)).toBe('Toxina, 6,5 U em 2 pontos, lote A1; Ácido, 0,3 ml em 2 pontos, lote A1');
});
