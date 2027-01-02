import { beforeEach, expect, it, vi } from 'vitest';
import type { ItemReceita } from '../nucleo/tipos';

/** Do texto da consulta ao rascunho: o que sobe para o servidor é um item por remédio, e o que não se conhece vai sem tipo. */
const CATALOGO = [{ id: 'dip', nome: 'Dipirona 500 mg', unidade: 'comprimido', tipo: 'simples' }, { id: 'los', nome: 'Losartana 50 mg', unidade: 'comprimido', tipo: 'simples' }];
const pede = vi.fn(async (_m: string, _r: string, c: { itens: ItemReceita[] }) => ({ id: 'r1', itens: c.itens }));
const le = vi.fn(async (u: string) => ({ itens: CATALOGO.filter((m) => m.nome.toLowerCase().startsWith(decodeURIComponent(u.split('=')[1]!).split(' ')[0]!.toLowerCase())) }));
vi.mock('../nucleo/api', async (de) => ({ ...(await de<object>()), pede, le }));
const { criaReceita } = await import('./cria');
const cria = async (texto: string): Promise<{ itens: ItemReceita[] }> => {
  await criaReceita({ paciente: { id: 'n', nome: 'Nair' }, atendimento_id: 'a1', texto });
  return { itens: pede.mock.calls.at(-1)![2].itens };
};
beforeEach(() => void pede.mockClear());

it('dois remédios na mesma frase viram dois itens, cada um com o seu jeito de tomar', async () => {
  const { itens } = await cria('Receito dipirona 500 mg 1 comprimido de 6 em 6 horas se dor e losartana 50 mg 1 comprimido por dia, uso contínuo.');
  expect(itens.map((i) => [i.medicamento_id, i.jeito, i.instrucao])).toEqual([['dip', 'texto', '1 comprimido de 6 em 6 horas se dor'], ['los', 'texto', '1 comprimido por dia, uso contínuo']]);
  // Cada um leva o seu pedaço, letra por letra: é por ele que o item se solta se o texto mudar, e só ele.
  expect(itens.map((i) => i.trecho)).toEqual(['Receito dipirona 500 mg 1 comprimido de 6 em 6 horas se dor', 'e losartana 50 mg 1 comprimido por dia, uso contínuo']);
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
it('a força que não está escrita não entra no papel, e nem a apresentação', async () => {
  const { itens } = await cria('Receito losartana 1 comprimido por dia.');
  expect(itens.map((i) => [i.medicamento_id, i.nome])).toEqual([[null, 'Losartana']]);
});
it('a leitura tocada vira item preso ao pedaço inteiro, e "Vai assim" leva a linha como está', async () => {
  const { itensDe } = await import('./cria'), { leRemedios } = await import('../atendimento/le');
  const [q] = leRemedios('Prescrevo dipirona 500 mg por 5 dias, digo, 7 dias.').naoLi;
  const [i] = await itensDe({ ...q!, entendi: false }, q!.leituras[1]);
  expect([i!.trecho, /digo|5 dias/.test(i!.instrucao), /7 dias/.test(i!.instrucao)]).toEqual([q!.frase, false, true]);
  const [z] = await itensDe({ trecho: 'Zarbinol 1 cp à noite', nome: 'Zarbinol', como: '1 cp à noite', entendi: false, frase: 'Zarbinol 1 cp à noite' });
  expect([z!.nome, z!.instrucao, z!.medicamento_id]).toEqual(['Zarbinol', '1 cp à noite', null]);
});
