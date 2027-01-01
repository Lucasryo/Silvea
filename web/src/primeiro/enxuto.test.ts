import { expect, it } from 'vitest';
import type { Chegada } from './chegada.svelte';
import { noPrimeiroDia, semConvenio, soOQueUsa } from './enxuto';

const L = ['hoje', 'agenda', 'atendimento', 'pacientes', 'receita', 'infusao', 'internacao', 'caixa', 'convenios', 'repasses', 'estoque', 'configuracoes'].map((raiz) => ({ raiz }));
const nomes = (r: Chegada['recebe'], aberta?: string): string[] => soOQueUsa(L, r, aberta).map((t) => t.raiz);
it('no primeiro dia o menu só tem o que se usa, e convênio só para quem atende', () => {
  expect(nomes('particular')).toEqual(['hoje', 'agenda', 'atendimento', 'pacientes', 'receita', 'caixa', 'configuracoes']);
  expect(nomes('os_dois')).toContain('convenios');
  expect(nomes('particular', 'estoque'), 'a tela aberta fica no menu').toContain('estoque');
});
it('quem só atende particular não vê convênio nem depois do primeiro dia, até cadastrar um', () => {
  const ve = (r: Chegada['recebe'], tem: boolean, aberta?: string): boolean => semConvenio(L, r, tem, aberta).some((t) => t.raiz === 'convenios');
  expect([ve('particular', false), ve('particular', true), ve('particular', false, 'convenios'), ve('os_dois', false), ve(null, false)]).toEqual([false, true, true, true, true]);
});
it('a primeira consulta de verdade, ou a primeira semana, devolve o menu inteiro', () => {
  const c = { respondido: true, dia: 1, fatos: { encerradas: 0 } } as Chegada;
  expect(noPrimeiroDia(c)).toBe(true);
  expect(noPrimeiroDia({ ...c, dia: 7 })).toBe(false);
  expect(noPrimeiroDia({ ...c, fatos: { ...c.fatos!, encerradas: 1 } })).toBe(false);
  expect(noPrimeiroDia({ ...c, respondido: false }) || noPrimeiroDia(null)).toBe(false);
});
