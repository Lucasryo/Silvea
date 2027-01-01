// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest';
import type { Eu, ItemReceita, Receita } from '../nucleo/tipos';

const pede = vi.fn();
const le = vi.fn(async () => ({ itens: [{ id: 'dip', nome: 'Dipirona 500 mg', unidade: 'comprimido', tipo: 'simples' }] }));
vi.mock('../nucleo/api', async (de) => ({ ...(await de<object>()), pede, le }));
const { sessao } = await import('../nucleo/sessao.svelte');
const { Receituario } = await import('./estado.svelte');

/** A receita aberta: o que trava antes de assinar e o que a pessoa resolve ali mesmo. */
const item = (nome: string, instrucao: string, p: Partial<ItemReceita> = {}): ItemReceita => ({ medicamento_id: 'm', nome, unidade: 'comprimido', tipo: 'simples', dose: null, vezes: null, se_precisar: false, dias: null, continuo: false, instrucao, quantidade: null, ...p });
const abre = (itens: ItemReceita[], p: Partial<Receita> = {}): InstanceType<typeof Receituario> => new Receituario({ id: 'r1', versao: 1, situacao: 'rascunho', itens, avisos: [], profissional: { id: 'marina' }, ...p } as unknown as Receita);
beforeEach(() => {
  pede.mockReset();
  pede.mockImplementation(async (_m: string, _r: string, c: { itens?: ItemReceita[] }) => ({ id: 'r1', versao: 2, situacao: 'rascunho', avisos: [], profissional: { id: 'marina' }, itens: c.itens ?? [] }));
  sessao.eu = { permissoes: ['Prescrever'], modulos: [], usuario: { id: 'u', profissional_id: 'marina' } } as unknown as Eu;
});

it('outro remédio no jeito de tomar trava a assinatura, e separar resolve', async () => {
  const r = abre([item('Amoxicilina 500 mg', 'de 8 em 8 horas por 7 dias e dipirona 500 mg 1 comprimido se dor')]);
  await expect(r.assina('1234', [])).rejects.toMatchObject({ codigo: 'remedio_dentro' });
  expect(pede.mock.calls.filter((c) => String(c[1]).includes('assinar'))).toEqual([]);
  expect(r.misturados.map((x) => x.outro.toLowerCase())).toEqual(['dipirona 500 mg']);
  await r.separa(r.misturados[0]!.chave);
  expect(r.linhas).toHaveLength(2);
  expect(r.linhas[0]!.instrucao + JSON.stringify(r.linhas[0])).not.toMatch(/dipirona/i);
  // O que saiu passa pelo catálogo, como o que se escreve na consulta: é dali que vêm o tipo e a alergia.
  expect(r.linhas[1]).toMatchObject({ nome: 'Dipirona 500 mg', medicamento_id: 'dip', dose: 1, se_precisar: true });
  expect(r.misturados).toEqual([]);
});
it('o tipo que falta vem do servidor, conta como dado faltando e some quando a pessoa diz', () => {
  const r = abre([item('Xilaroba 10 mg', '1 comprimido por dia por 5 dias', { medicamento_id: null, dose: 1, vezes: 1, dias: 5, quantidade: 5 })], { id: 'r2', falta_tipo: [0] } as Partial<Receita>);
  expect(r.faltando).toHaveLength(1);
  r.dizTipo(r.linhas[0]!.chave, 'antibiotico');
  expect(r.linhas[0]).toMatchObject({ tipo: 'antibiotico', tipo_dito: true, falta_tipo: false });
});
