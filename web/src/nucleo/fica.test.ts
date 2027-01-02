import { expect, it, vi } from 'vitest';
import { Espera, fica } from './fica';

const o = (de: string, para: string, vistos: string[] = [], naRede = false) => fica({ de, para, naRede, visto: (x) => vistos.includes(x) });

it('sem internet, tocar em Receita não troca o texto da consulta por um erro', () => {
  expect(o('/atendimento/a1', '/receita')).toBe(true);
  expect(o('/atendimento/a1', '/receita', ['receita']), 'mesmo já aberta: ela precisa do servidor').toBe(true);
  expect(o('/atendimento/a1', '/atendimento/a1/imagens')).toBe(true);
  expect(o('/atendimento/a1/imagens', '/atendimento/a2', ['/atendimento/a1'])).toBe(true);
});
it('a parte que já abriu e o próprio texto continuam à mão', () => {
  expect(o('/atendimento/a1', '/atendimento/a1/imagens', ['/atendimento/a1/imagens'])).toBe(false);
  expect(o('/atendimento/a1/imagens', '/atendimento/a1?x=1')).toBe(false);
  expect(o('/atendimento/a1', '/atendimento/a1?ve=2')).toBe(false);
});
it('nas outras telas, fica quando a próxima ainda não desceu para o aparelho', () => {
  expect(o('/hoje', '/caixa', ['hoje'])).toBe(true);
  expect(o('/hoje', '/agenda?dia=2026-12-21', ['hoje', 'agenda'])).toBe(false);
});
it('com internet, ninguém é segurado', () => expect(o('/atendimento/a1', '/receita', [], true)).toBe(false));
it('a tela pedida sem internet abre quando ela volta, uma vez só', () => {
  const e = new Espera(), vai = vi.fn(), oferece = vi.fn();
  e.pede('/hoje', vai);
  expect(vai).not.toHaveBeenCalled();
  e.voltou('/hoje?x=1', oferece);
  e.voltou('/hoje', oferece);
  expect(oferece).not.toHaveBeenCalled();
  expect(vai).toHaveBeenCalledOnce();
});
it('vale a última pedida, e quem já foi para outro lugar não é puxado de volta', () => {
  const e = new Espera(), a = vi.fn(), b = vi.fn(), oferece = vi.fn();
  e.pede('/hoje', a);
  e.pede('/hoje', b);
  e.voltou('/hoje', oferece);
  expect([a.mock.calls.length, b.mock.calls.length]).toEqual([0, 1]);
  e.pede('/hoje', a);
  e.andou('/agenda');
  e.voltou('/hoje', oferece);
  expect(a).not.toHaveBeenCalled();
});
it('quem voltou a escrever não perde o lugar: a tela é oferecida', () => {
  const e = new Espera(), vai = vi.fn(), oferece = vi.fn();
  e.pede('/atendimento/a1', vai);
  e.escreveu();
  e.voltou('/atendimento/a1', oferece);
  expect(vai).not.toHaveBeenCalled();
  expect(oferece).toHaveBeenCalledExactlyOnceWith(vai);
});
