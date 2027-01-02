// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest';
import type { Documento, ItemReceita, Receita } from '../nucleo/tipos';

const pede = vi.fn();
const le = vi.fn();
vi.mock('../nucleo/api', async (de) => ({ ...(await de<object>()), pede, le }));
const { ErroApi } = await import('../nucleo/api');
const { assina, daReceita, doDocumento, folhasDaConsulta } = await import('./saida');
const { preparado } = await import('./documento');
const { prontos } = await import('../receita/separa');

const item = (nome: string, p: Partial<ItemReceita> = {}): ItemReceita => ({ medicamento_id: 'm', nome, unidade: 'comprimido', tipo: 'simples', dose: 1, vezes: 3, se_precisar: false, dias: 7, continuo: false, instrucao: '1 comprimido de 8 em 8 horas por 7 dias', quantidade: 21, ...p });
const receita = (itens: ItemReceita[], p: Partial<Receita> = {}): Receita => ({ id: 'r1', versao: 3, itens, avisos: [], situacao: 'rascunho', ...p }) as unknown as Receita;
const doc = (p: Partial<Documento> = {}): Documento => ({ id: 'd1', versao: 2, titulo: 'Atestado', campos: { dias: '2' }, faltam: [], base: 'Afastamento por [dias] dias.', texto: 'Afastamento por 2 dias.', ...p }) as unknown as Documento;

beforeEach(async () => {
  pede.mockReset();
  await prontos();
});

it('receita pronta entra com o que vai escrito nela', () => {
  const p = daReceita(receita([item('Amoxicilina 500 mg')]));
  expect([p.prende, p.titulo, p.linhas.length]).toEqual(['', 'Receita', 1]);
  expect(p.linhas[0]).toContain('Amoxicilina 500 mg');
});
it('remédio fora do catálogo se diz na lista', () => expect(daReceita(receita([item('Xilaroba 10 mg', { medicamento_id: null, tipo_dito: true })], { desconhecidos: [0] } as Partial<Receita>)).fora).toEqual(['Xilaroba 10 mg']));
it('remédio no jeito de tomar de outro, tipo por dizer e alergia prendem: só se assina na folha', () => {
  expect(daReceita(receita([item('Amoxicilina 500 mg', { instrucao: '8 em 8 horas e dipirona 1 comprimido se dor' })])).prende).toMatch(/Dipirona está no jeito de tomar de Amoxicilina/i);
  expect(daReceita(receita([item('Xilaroba 10 mg', { medicamento_id: null })], { faltas: [{ item: 0, oque: 'tipo', texto: 'diga o tipo de receita.' }] } as Partial<Receita>)).prende).toContain('o tipo de receita');
  const alergia = { id: 'alergia:1:penicilina', item: 0, tipo: 'alergia', texto: 'Alergia a penicilina.', trava: true };
  expect(daReceita(receita([item('Amoxicilina 500 mg')], { avisos: [alergia] } as unknown as Partial<Receita>)).prende).toBe('Alergia a penicilina.');
});
it('a lacuna sai com o nome do modelo, com acento', () => {
  expect(doDocumento(doc({ base: 'Das [hora de chegada] às [Hora de saída].', campos: { 'hora de saida': '10:40' } })).linhas).toEqual(['Hora de saída: 10:40']);
});
it('com a consulta aberta, o papel começado já não falta; encerrada, falta emitir', () => {
  const t = [preparado({ tipo: 'atestado' }, { situacao: 'rascunho' }, true), preparado({ tipo: 'atestado' }, { situacao: 'rascunho' }, false), preparado({ tipo: 'atestado' }, undefined, true), preparado({ tipo: 'exame' }, { situacao: 'assinado' }, false)];
  expect(t).toEqual([true, false, false, true]);
});
it('documento com campo vazio se assina na folha dele, e o com CID entra no PIN com a autorização perguntada', async () => {
  expect(doDocumento(doc()).prende).toBe('');
  expect(doDocumento(doc({ faltam: ['dias'] })).prende).toBe('Falta preencher dias');
  const comCid = doDocumento(doc({ texto: 'CID J03.9' }));
  expect([comCid.prende, comCid.cid, doDocumento(doc()).cid]).toEqual(['', true, undefined]);
  pede.mockResolvedValue({ itens: [{ id: 'd1', assinado: true }] });
  await assina('1234', [comCid], true);
  await assina('1234', [comCid], false);
  expect(pede.mock.calls.map((c) => (c[2] as { itens?: unknown[] }).itens?.[0] ?? c[2])).toEqual([expect.objectContaining({ cid_autorizado: true }), expect.objectContaining({ cid_autorizado: true })]);
});
const dois = [daReceita(receita([item('Losartana 50 mg')], { avisos: [{ id: 'dose:0', item: 0, tipo: 'ritmo', texto: 'Confira.', trava: false }] } as unknown as Partial<Receita>)), doDocumento(doc())];
it('com o lote, vai um pedido só, com a versão e a ciência de cada um', async () => {
  pede.mockResolvedValue({ itens: [{ id: 'r1', assinado: true }, { id: 'd1', assinado: false, erro: { codigo: 'versao_antiga', mensagem: 'Mudou em outra tela.' } }] });
  expect(await assina('1234', dois, true)).toEqual({ d1: 'Mudou em outra tela.' });
  expect(pede.mock.calls).toEqual([['POST', '/assinar-lote', { pin: '1234', itens: [{ tipo: 'receita', id: 'r1', versao: 3, cientes: [{ id: 'dose:0' }] }, { tipo: 'documento', id: 'd1', versao: 2, cientes: [] }] }, { repete: true }]]);
});
it('sem o lote, cada papel vai na rota dele, com o PIN em cada uma', async () => {
  pede.mockResolvedValueOnce({}).mockRejectedValueOnce(new ErroApi(409, 'versao_antiga', 'Mudou em outra tela.'));
  expect(await assina('1234', dois, false)).toEqual({ d1: 'Mudou em outra tela.' });
  expect(pede.mock.calls.map((c) => [c[1], (c[2] as { pin: string }).pin])).toEqual([['/receitas/r1/assinar', '1234'], ['/documentos/d1/emitir', '1234']]);
});
it('PIN errado para no primeiro, e nada mais é tentado', async () => {
  pede.mockRejectedValue(new ErroApi(401, 'pin_errado', 'PIN errado.'));
  await expect(assina('0000', dois, false)).rejects.toThrow('PIN errado.');
  expect(pede).toHaveBeenCalledTimes(1);
});
it('já assinado em outra tela conta como saiu', async () => {
  pede.mockRejectedValueOnce(new ErroApi(409, 'assinada', 'Já foi.')).mockResolvedValueOnce({});
  expect(await assina('1234', dois, false)).toEqual({});
});
it('dose improvável só se confirma na folha, digitando o número: não entra no PIN de encerrar', () => {
  const a = (id: string) => daReceita(receita([item('Losartana 50 mg')], { avisos: [{ id, item: 0, tipo: 'ritmo', texto: 'Confira.', trava: false }] } as unknown as Partial<Receita>));
  expect(a('dose:losartana:40x2').prende).toBe('Confira a dose na folha da receita');
  expect([a('nao_bate:losartana').prende, a('nao_bate:losartana').avisos.length]).toEqual(['', 1]);
});
it('dois remédios no nome prendem a receita, com os dois nomes', () => {
  expect(daReceita(receita([item('Dipirona 500 mg, amoxicilina 500 mg', { medicamento_id: null, tipo_dito: true })])).prende).toBe('Há dois remédios no nome de um item: Dipirona 500 mg e amoxicilina 500 mg');
});
it('papel cancelado não entra no que se imprime da consulta', async () => {
  const d = (id: string, situacao: string): object => ({ id, situacao, titulo: 'Atestado', atendimento_id: 'a1' });
  le.mockImplementation(async (u: string) => (u.startsWith('/documentos?') ? { itens: [d('d1', 'emitido'), d('d2', 'cancelado'), d('d3', 'rascunho')] } : d(u.split('/').pop()!, 'emitido')));
  expect((await folhasDaConsulta({ id: 'a1', paciente: { id: 'n' }, receitas: [] } as never)).map((x) => x.caminho)).toEqual(['/documentos/d1/papel']);
});
