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
  expect(r.linhas[1]).toMatchObject({ nome: 'Dipirona 500 mg', medicamento_id: 'dip', jeito: 'texto', instrucao: '1 comprimido se dor' });
  expect(r.misturados).toEqual([]);
});
it('o tipo que falta vem do servidor, conta como dado faltando e some quando a pessoa diz', () => {
  const r = abre([item('Xilaroba 10 mg', '1 comprimido por dia por 5 dias', { medicamento_id: null, dose: 1, vezes: 1, dias: 5, quantidade: 5 })], { id: 'r2', falta_tipo: [0], faltas: [{ item: 0, oque: 'tipo', texto: 'diga o tipo de receita.' }] } as Partial<Receita>);
  expect(r.faltando).toHaveLength(1);
  r.dizTipo(r.linhas[0]!.chave, 'antibiotico');
  expect(r.linhas[0]).toMatchObject({ tipo: 'antibiotico', tipo_dito: true, falta_tipo: false });
});
const nome = (t: string, p: Partial<Receita> = {}) => abre([item(t, '1 comprimido de 8 em 8 horas por 3 dias', { medicamento_id: null, tipo_dito: true, dose: 1, vezes: 3, dias: 3, quantidade: 9 })], { ...p, id: crypto.randomUUID() } as Partial<Receita>);
it('dois remédios no nome travam e viram dois itens, e o segundo ainda pede como tomar', async () => {
  const r = nome('Dipirona 500 mg, amoxicilina 500 mg');
  await expect(r.assina('1234', [])).rejects.toMatchObject({ codigo: 'remedio_dentro', message: expect.stringContaining('Há dois remédios no nome') });
  expect(r.misturados).toMatchObject([{ noNome: true, outro: 'amoxicilina 500 mg' }]);
  await r.separa(r.linhas[0]!.chave);
  expect(r.linhas).toHaveLength(2);
  expect([r.misturados, r.linhas[1]!.dose]).toEqual([[], null]);
});
it('quando só o servidor vê os dois nomes, a recusa dele abre o mesmo caminho', async () => {
  const r = nome('Dipirona 500 mg, amoxacilinna 500 mg');
  const { ErroApi } = await import('../nucleo/api');
  pede.mockImplementation(async (_m: string, u: string, c: { itens?: ItemReceita[] }) => {
    if (u.endsWith('/assinar')) throw new ErroApi(422, 'remedio_dentro', 'Item 1: há dois remédios no nome, Dipirona 500 mg e amoxacilinna 500 mg. Ponha cada um num item.');
    return { id: 'r1', versao: 2, situacao: 'rascunho', avisos: [], profissional: { id: 'marina' }, itens: c.itens ?? [] };
  });
  await expect(r.assina('1234', [])).rejects.toMatchObject({ codigo: 'remedio_dentro' });
  expect(r.misturados).toMatchObject([{ noNome: true, outro: 'amoxacilinna 500 mg' }]);
});
it('juntos por "+" é pergunta: não trava, e separar continua à mão', async () => {
  const r = nome('Dipirona 500 mg + amoxicilina 500 mg', { avisos: [{ id: 'dois_no_nome:x', item: 0, tipo: 'ritmo', texto: 'X: há dois remédios no nome, Dipirona 500 mg e amoxicilina 500 mg. Se não é um produto só, ponha cada um num item.', certeza: 'media', trava: false }] } as Partial<Receita>);
  await vi.waitFor(async () => { await r.separa('nada'); expect(r.misturados).toEqual([]); });
  await new Promise((f) => setTimeout(f, 50));
  await r.separa(r.linhas[0]!.chave);
  expect(r.linhas).toHaveLength(2);
});
it('receita de paciente errado guarda o recado, para oferecer apagar', async () => {
  const r = abre([item('Losartana 50 mg', '1 comprimido por dia por 30 dias', { dose: 1, vezes: 1, dias: 30, quantidade: 30 })], { id: 'r9' } as Partial<Receita>);
  const { ErroApi } = await import('../nucleo/api');
  pede.mockRejectedValue(new ErroApi(409, 'paciente_errado', 'O atendimento desta receita foi marcado como paciente errado.'));
  await expect(r.assina('1234', [])).rejects.toMatchObject({ codigo: 'paciente_errado' });
  expect(r.errado).toContain('paciente errado');
});
