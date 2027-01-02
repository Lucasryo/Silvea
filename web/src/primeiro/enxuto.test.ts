import { expect, it } from 'vitest';
import type { Chegada } from './chegada.svelte';
import { convenioDeSempre, falaDeConvenio, noPrimeiroDia, semConvenio, soOQueUsa } from './enxuto';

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
it('na ficha, a mesma regra: convênio só aparece em quem tem um, ou na clínica que atende', () => {
  expect([falaDeConvenio('particular', false, null), falaDeConvenio('particular', false, 'Unimed'), falaDeConvenio('particular', true, null), falaDeConvenio('os_dois', false, null), falaDeConvenio(null, false, null)]).toEqual([false, true, true, true, true]);
});
it('a primeira consulta de verdade, ou a primeira semana, devolve o menu inteiro', () => {
  const c = { respondido: true, dia: 1, fatos: { encerradas: 0 } } as Chegada;
  expect(noPrimeiroDia(c)).toBe(true);
  expect(noPrimeiroDia({ ...c, dia: 7 })).toBe(false);
  expect(noPrimeiroDia({ ...c, fatos: { ...c.fatos!, encerradas: 1 } })).toBe(false);
  expect(noPrimeiroDia({ ...c, respondido: false }) || noPrimeiroDia(null)).toBe(false);
});
it('quem só atende por um convênio já tem ele na ficha nova', () => {
  const um = [{ id: 'unimed' }], dois = [...um, { id: 'bradesco' }];
  expect([convenioDeSempre('convenio', um), convenioDeSempre('convenio', dois), convenioDeSempre('os_dois', um), convenioDeSempre('convenio', null), convenioDeSempre(null, um)]).toEqual(['unimed', null, null, null, null]);
});
