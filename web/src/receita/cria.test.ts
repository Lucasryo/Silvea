import { beforeEach, expect, it, vi } from 'vitest';
import type { ItemReceita } from '../nucleo/tipos';

/** Do texto da consulta ao rascunho: o que sobe para o servidor é um item por remédio, e o que não se conhece vai sem tipo. */
const CATALOGO = [{ id: 'dip', nome: 'Dipirona 500 mg', unidade: 'comprimido', tipo: 'simples' }, { id: 'los', nome: 'Losartana 50 mg', unidade: 'comprimido', tipo: 'simples' }];
const pede = vi.fn(async (_m: string, _r: string, c: { itens: ItemReceita[] }) => ({ id: 'r1', itens: c.itens }));
const le = vi.fn(async (u: string) => ({ itens: CATALOGO.filter((m) => m.nome.toLowerCase().startsWith(decodeURIComponent(u.split('=')[1]!).split(' ')[0]!.toLowerCase())) }));
vi.mock('../nucleo/api', async (de) => ({ ...(await de<object>()), pede, le }));
const { criaReceita } = await import('./cria');
const cria = async (texto: string): Promise<{ itens: ItemReceita[]; duvida: string[] }> => {
  const r = await criaReceita({ paciente: { id: 'n', nome: 'Nair' }, atendimento_id: 'a1', texto });
  return { itens: pede.mock.calls.at(-1)![2].itens, duvida: r.duvida };
};
beforeEach(() => void pede.mockClear());

it('dois remédios na mesma frase viram dois itens, cada um com o seu jeito de tomar', async () => {
  const { itens } = await cria('Receito dipirona 500 mg 1 comprimido de 6 em 6 horas se dor e losartana 50 mg 1 comprimido por dia, uso contínuo.');
  expect(itens.map((i) => [i.medicamento_id, i.jeito, i.instrucao])).toEqual([['dip', 'texto', '1 comprimido de 6 em 6 horas se dor'], ['los', 'texto', '1 comprimido por dia, uso contínuo']]);
  // A frase inteira vai junto: é por ela que o item se solta se o texto mudar.
  expect(itens.every((i) => i.trecho?.startsWith('Receito dipirona 500 mg'))).toBe(true);
});
it('fora do catálogo não nasce em Simples: sobe sem tipo', async () => {
  const { itens } = await cria('Receito Xilaroba 10 mg 1 comprimido por dia por 5 dias.');
  expect(itens).toHaveLength(1);
  expect(itens[0]!.medicamento_id).toBeNull();
  expect('tipo' in itens[0]!).toBe(false);
});
it('remédio suspenso não entra', async () => {
  expect((await cria('Suspendo losartana 50 mg. Receito dipirona 500 mg de 6 em 6 horas por 3 dias.')).itens.map((i) => i.medicamento_id)).toEqual(['dip']);
});
it('o que já está em outra receita da consulta não entra de novo', async () => {
  await criaReceita({ paciente: { id: 'n', nome: 'Nair' }, atendimento_id: 'a1', texto: 'Receito dipirona 500 mg de 6 em 6 horas por 3 dias e losartana 50 mg 1 comprimido por dia.', ja: ['Losartana 50 mg'] });
  expect(pede.mock.calls.at(-1)![2].itens.map((i) => i.medicamento_id)).toEqual(['dip']);
});
