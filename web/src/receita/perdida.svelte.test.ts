// @vitest-environment happy-dom
import { afterEach, expect, it, vi } from 'vitest';
import { Papelada } from '../documentos/estado.svelte';
import { Folha } from '../infusao/estado.svelte';
import type { Documento, Infusao, Receita } from '../nucleo/tipos';
import { Receituario } from './estado.svelte';

afterEach(() => vi.unstubAllGlobals());
/** O servidor já assinou, e só a resposta da primeira vez se perdeu: recusa a segunda e mostra a folha como está. */
function servidor(codigo: string, folha: object): void {
  vi.stubGlobal('fetch', async (_u: string, i: RequestInit) => (i.method === 'GET' ? new Response(JSON.stringify(folha)) : new Response(JSON.stringify({ erro: { codigo, mensagem: 'Já foi.' } }), { status: 409 })));
}
const base = { id: 'x', versao: 1, situacao: 'rascunho', itens: [], avisos: [], paciente: { id: 'teresa' }, profissional: { id: 'marina' }, base: '', texto: '', titulo: '', campos: {} };

it('assinar de novo a receita que já foi assinada mostra a receita assinada', async () => {
  const r = new Receituario(base as unknown as Receita);
  servidor('assinada', { ...base, versao: 2, situacao: 'assinada' });
  await r.assina('2468', []);
  expect(r.dados.situacao).toBe('assinada');
});
it('a folha de infusão também', async () => {
  const f = new Folha(base as unknown as Infusao);
  servidor('assinada', { ...base, versao: 2, situacao: 'assinada' });
  await f.assina('2468', []);
  expect(f.dados.situacao).toBe('assinada');
});
it('e o documento emitido', async () => {
  const d = new Papelada(base as unknown as Documento);
  servidor('emitido', { ...base, versao: 2, situacao: 'emitido' });
  await d.emite('2468', false);
  expect(d.dados.situacao).toBe('emitido');
});
it('PIN errado continua chegando a quem assina', async () => {
  const r = new Receituario(base as unknown as Receita);
  servidor('pin', base);
  await expect(r.assina('0000', [])).rejects.toThrow('Já foi.');
});
