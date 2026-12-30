import { expect, it } from 'vitest';
import { difere, dizDifere, noSite } from './noSite';

const site = noSite('essencial')!;
const NOMES: Record<string, string> = { estoque: 'Estoque', repasses: 'Repasses' };
const nome = (id: string): string => NOMES[id] ?? id;
it('plano igual ao do site não avisa nada', () => {
  const p = { id: 'essencial', fora: [...site.fora].reverse(), usuarios_ate: site.ate };
  expect(difere(p)).toBeNull();
  expect(dizDifere(p, nome)).toBe('');
});
it('diz o que falta sem o site avisar, e o que o plano leva a mais', () => {
  const p = { id: 'essencial', fora: [...site.fora.filter((m) => m !== 'repasses'), 'estoque'], usuarios_ate: site.ate };
  expect(difere(p)).toEqual({ falta: ['estoque'], sobra: ['repasses'], pessoas: false });
  expect(dizDifere(p, nome)).toBe('Não leva Estoque, e o site não avisa. Leva Repasses, e o site diz que não.');
  expect(dizDifere({ ...p, fora: site.fora, usuarios_ate: 3 }, nome)).toBe('No site cabe uma pessoa.');
  expect(difere({ id: 'rede', fora: [], usuarios_ate: 60 })).toEqual({ falta: [], sobra: [], pessoas: true });
  expect(dizDifere({ id: 'rede', fora: [], usuarios_ate: 60 }, nome)).toBe('No site cabem até 10 pessoas.');
});
it('diferença comprida não vira parágrafo', () => {
  expect(dizDifere({ id: 'rede', fora: ['a', 'b', 'c', 'd', 'e'], usuarios_ate: 10 }, nome)).toBe('Não leva a, b, c e mais 2, e o site não avisa.');
});
it('plano que o site não mostra não se compara', () => {
  expect(difere({ id: 'combinado', fora: ['estoque'], usuarios_ate: 2 })).toBeNull();
});
