import { expect, test } from 'vitest';
import type { ItemEstoque } from '../gestao/tipos';
import { emOrdem, emTexto, manchete, porQueNao, porQueNaoCadastra, quanto, vale, leValidade } from './conta';

const item = (p: Partial<ItemEstoque>): ItemEstoque => ({ id: 'a', nome: 'Luva M', unidade: 'caixa', unidades: 'caixas', passo: 5, entrega_dias: 7, ativo: true, saldo: 2, vencido: 0, uso_por_dia: 0.5, falta_dias: 4, acaba_em: null, vence_antes: [], pedir: true, lotes: [], versao: 1, ...p });

test('pede embalagens inteiras que duram até a próxima compra', () => {
  // 0,5 por dia, 52 dias: 26, menos 2 na prateleira, em caixas de 5.
  expect(quanto(item({}))).toBe(25);
  // O que vence antes do uso não conta como estoque.
  expect(quanto(item({ saldo: 26, vence_antes: [{ lote_id: 'x', quantidade: 6, vence_em: '2026-12-25' }] }))).toBe(10);
  expect(quanto(item({ saldo: 400 }))).toBe(0);
  expect(quanto(item({ uso_por_dia: 0 }))).toBe(0);
  // Zerado e sem uso no mês também entra no pedido, com uma embalagem.
  expect(quanto(item({ uso_por_dia: 0, saldo: 0 }))).toBe(5);
});
test('a manchete responde antes da lista', () => {
  expect(manchete([item({})])).toBe('Luva M acaba antes da entrega.');
  expect(manchete([item({}), item({ nome: 'Gaze' })])).toBe('Luva M e Gaze acabam antes da entrega.');
  expect(manchete([item({ pedir: false })])).toBe('Nada acaba antes da entrega.');
  expect(manchete([])).toBe('O estoque começa aqui.');
  expect(manchete([item({ saldo: 0 })])).toBe('Luva M acabou.');
  expect(manchete([item({ saldo: 0 }), item({ nome: 'Gaze' })])).toBe('Luva M e Gaze acabaram ou acabam antes da entrega.');
});
test('a quantidade que não serve diz por quê', () => {
  expect([3, 0, -2, 1.5, null].map((n) => Boolean(porQueNao(n, false)))).toEqual([false, true, true, true, true]);
  expect(porQueNao(0, true)).toBe('');
  expect([porQueNaoCadastra(5, 7), Boolean(porQueNaoCadastra(0, 7)), Boolean(porQueNaoCadastra(5, -1))]).toEqual(['', true, true]);
});
test('ordem, corte e texto do pedido', () => {
  const g = item({ nome: 'Gaze', falta_dias: null, pedir: false });
  expect(emOrdem([g, item({})]).map((i) => i.nome)).toEqual(['Luva M', 'Gaze']);
  expect([vale(g), vale(item({ pedir: false, falta_dias: 21 })), vale(item({ pedir: false, falta_dias: 22 }))]).toEqual([false, true, false]);
  expect(emTexto('Lumiar', [{ i: item({}), n: 25 }, { i: g, n: 0 }])).toBe('Pedido da Lumiar\n\nLuva M: 25 caixas');
});

test('lê a validade como está na embalagem', () => {
  expect(['08/2028', '2/28', '15/08/2028', '29.02.2027', '13/2028', 'agosto'].map(leValidade)).toEqual(['2028-08-31', '2028-02-29', '2028-08-15', null, null, null]);
});
