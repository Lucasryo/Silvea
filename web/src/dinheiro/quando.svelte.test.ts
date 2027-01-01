// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

/** O dia à mão, nos dias do ano em que dois nomes caem na mesma data. */
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le: async () => ({ itens: [] }), pede: async () => ({}), tudo: async () => ({ itens: [] }) }));

import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import PopEncerrar from '../repasses/PopEncerrar.svelte';
import PopRegra from '../repasses/PopRegra.svelte';
import Quando from './Quando.svelte';

let peca: Record<string, unknown> | undefined;
const dias = (nome: string): string[] => {
  const g = [...document.querySelectorAll('[role="radiogroup"]')].find((x) => document.getElementById(x.getAttribute('aria-labelledby') ?? '')?.textContent === nome);
  if (!g) throw new Error(`Sem ${nome} em: ${document.body.textContent}`);
  return [...g.querySelectorAll('button')].map((b) => b.textContent);
};
const hoje = (d: string): void => {
  vi.useFakeTimers({ toFake: ['Date'], now: new Date(`${d}T13:00:00Z`) });
  sessao.eu = { usuario: { id: 'sofia' }, modulos: [], permissoes: [] } as unknown as Eu;
  sessao.agora = Date.now();
};
afterEach(async () => {
  if (peca) await unmount(peca);
  peca = undefined;
  document.body.innerHTML = '';
  vi.useRealTimers();
});

describe('escolher o dia', () => {
  it('dois nomes para a mesma data viram um, e escolher outro continua valendo', () => {
    const muda = vi.fn();
    const opcoes = [{ v: '2027-02-01', t: 'Hoje' }, { v: '2027-02-01', t: 'Começo do mês' }, { v: '2027-02-08', t: 'Em uma semana' }];
    peca = mount(Quando, { target: document.body, props: { nome: 'Vale a partir de', opcoes, valor: '2027-02-01', onmuda: muda } });
    flushSync();
    expect(dias('Vale a partir de')).toEqual(['Hoje', 'Em uma semana', 'Outro dia']);
    expect([...document.querySelectorAll('[aria-checked="true"]')].map((b) => b.textContent)).toEqual(['Hoje']);
    document.querySelectorAll<HTMLButtonElement>('[role="radio"]')[1]!.click();
    expect(muda).toHaveBeenCalledWith('2027-02-08');
  });
  it('a regra de repasse abre no dia 1º do mês', () => {
    hoje('2027-02-01');
    peca = mount(PopRegra, { target: document.body, props: { quem: [{ id: 'marina', nome: 'Marina' }], regras: [], procs: [], convs: [], mes: '2027-02', de: undefined, onfecha: () => {}, onmudou: () => {} } as never });
    flushSync();
    expect(dias('Começa em')).toEqual(['1º de fevereiro', '1º de março', 'Outro dia']);
  });
  it('encerrar a regra abre no último dia do mês', () => {
    hoje('2027-01-31');
    peca = mount(PopEncerrar, { target: document.body, props: { r: { id: 'r', de: '2026-12-01', versao: 1 }, nome: 'Consulta', de: undefined, onfecha: () => {}, onmudou: () => {} } as never });
    flushSync();
    expect(dias('Último dia em que vale')).toEqual(['Hoje', 'Outro dia']);
  });
});
