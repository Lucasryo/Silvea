import { expect, it } from 'vitest';
import type { Plano } from '../gestao/tipos';
import { avisosDoSite, cartaoDe, doSite, telefone } from './noSite';

const plano = (id: string, mais: Partial<Plano> = {}): Plano => ({ id, nome: id, preco: 100, usuarios_ate: 3, pessoa_a_mais: null, fora: [], versao: 1, no_site: true, ordem: 1, destaque: false, para: null, resolve: null, ...mais });
const nome = (m: string): string => ({ estoque: 'Estoque', repasses: 'Repasses' })[m] ?? m;
const diz = (planos: Plano[], parados: { id: string; nome: string }[] = []): string[] => avisosDoSite(planos, parados, nome).map((a) => a.t);

it('o site mostra os que estão nele, na ordem do painel', () => {
  expect(doSite([plano('b', { ordem: 2 }), plano('combinado', { no_site: false }), plano('a')]).map((p) => p.id)).toEqual(['a', 'b']);
  expect(cartaoDe(plano('a', { usuarios_ate: null, pessoa_a_mais: 900 })).pessoa).toBeNull();
});
it('o número se lê como gente escreve', () => {
  expect([telefone('5511987654321'), telefone('551133334444'), telefone('outro')]).toEqual(['(11) 98765-4321', '(11) 3333-4444', 'outro']);
});
it('plano que cresce de um para o outro não avisa nada', () => {
  expect(diz([plano('a', { usuarios_ate: 1, fora: ['repasses'] }), plano('b', { ordem: 2 }), plano('c', { ordem: 3, usuarios_ate: null })])).toEqual([]);
});
it('diz o que atrapalha quem compra', () => {
  expect(diz([plano('a', { preco: 0 }), plano('b', { ordem: 2, usuarios_ate: 1, fora: ['estoque', 'repasses'] })])).toEqual([
    'O plano a está no site sem preço, e ninguém consegue assinar.',
    'O b não leva Estoque e Repasses, e o a, que vem antes, leva.',
    'No b cabe menos gente do que no a, que vem antes.',
  ]);
  expect(diz([plano('a'), plano('b', { ordem: 2, fora: ['v', 'w', 'x', 'y', 'z'] })])).toEqual(['O b não leva v, w, x e mais 2, e o a, que vem antes, leva.']);
  // Só avisa do que o site anuncia.
  const parados = [{ id: 'estoque', nome: 'Estoque' }];
  expect(diz([plano('a')], parados)).toEqual(['Estoque está parado em todas as clínicas, e o site diz que vem no plano.']);
  expect(diz([plano('a', { fora: ['estoque'] })], parados)).toEqual([]);
  expect(diz([plano('a', { preco: 0, no_site: false })], parados)).toEqual([]);
});
