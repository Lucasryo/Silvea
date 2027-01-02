import { expect, it } from 'vitest';
import { fica } from './fica';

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
