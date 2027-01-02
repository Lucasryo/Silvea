// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Atendimento, Documento, Eu, Receita } from '../nucleo/tipos';

/** Consulta cheia, um PIN: a receita e o atestado feitos nela voltam para a consulta sem pedir PIN, e saem no que encerra. */
const V = vi.hoisted(() => ({ situacao: 'aberto' }));
const doc = { id: 'd1', versao: 1, titulo: 'Atestado', situacao: 'rascunho', assina: 'profissional', atendimento_id: 'a1', base: 'CID J03.9. Repouso.', texto: 'CID J03.9. Repouso.', campos: {}, sozinhos: {}, faltam: [], por: 'Dra. Marina', criado_em: '2026-12-21T13:00:00Z', paciente: { id: 'nair', nome: 'Nair Coelho' }, profissional: { id: 'marina', nome: 'Dra. Marina' } } as unknown as Documento;
const receita = { id: 'r1', versao: 1, situacao: 'rascunho', atendimento_id: 'a1', avisos: [], folhas: [], paciente: { id: 'nair', nome: 'Nair Coelho' }, profissional: { id: 'marina', nome: 'Dra. Marina' }, itens: [{ medicamento_id: 'm', nome: 'Losartana 50 mg', unidade: 'comprimido', tipo: 'simples', dose: 1, vezes: 1, dias: 30, continuo: false, se_precisar: false, instrucao: '1 comprimido por dia por 30 dias', quantidade: 30 }] } as unknown as Receita;
const a = { id: 'a1', texto: 'Hipertensa em seguimento.', paciente: doc.paciente, profissional: doc.profissional, receitas: [], alergias: [], alergias_escritas: [], alergia_perguntada: { em: '2026-12-21' } } as unknown as Atendimento;
const pede = vi.fn(async (..._: unknown[]): Promise<unknown> => ({ ...doc, itens: [{ id: 'd1', assinado: true }] }));
vi.mock('../nucleo/api', async (o) => ({
  ...(await o<object>()), pede,
  le: async (u: string) => (u.startsWith('/atendimentos/') ? { ...a, situacao: V.situacao } : u === '/documentos/d1' ? doc : u.startsWith('/documentos?') ? { itens: [doc] } : { itens: [], escritas: [], contadas: [], perguntada: { em: '2026-12-21' } }),
}));
const { sessao } = await import('../nucleo/sessao.svelte');
const { rota } = await import('../nucleo/rota.svelte');
const { SISTEMAS } = await import('../areas/sistemas');
const { default: Papel } = await import('../documentos/Escreve.svelte');
const { default: Remedios } = await import('../receita/Escreve.svelte');
const { default: Saida } = await import('./Saida.svelte');

let tela: Record<string, unknown> | undefined;
const acha = (diz: RegExp): Promise<HTMLButtonElement> => vi.waitFor(() => {
  flushSync();
  const b = [...document.querySelectorAll('button')].find((x) => diz.test(x.textContent.trim()) && !x.disabled);
  if (!b) throw new Error(`sem ${diz.source} em: ${[...document.querySelectorAll('button')].map((x) => x.textContent.trim()).join(' | ')}`);
  return b;
});
beforeEach(() => {
  // A animação do happy-dom, quando se corta, reclama sem ninguém para ouvir.
  Element.prototype.animate = (() => ({ cancel: () => {}, finished: Promise.resolve(), onfinish: null })) as unknown as Element['animate'];
  V.situacao = 'aberto';
  pede.mockClear();
  vi.stubGlobal('scrollTo', () => {});
  sessao.sistemas = { SISTEMAS } as unknown as typeof sessao.sistemas;
  sessao.clinica = { id: 'c', nome: 'Lumiar', fuso: 'America/Sao_Paulo' } as unknown as typeof sessao.clinica;
  sessao.eu = { permissoes: ['Prescrever', 'EditarProntuario', 'VerProntuario', 'VerDocumentos'], modulos: ['assinar_lote'], clinica: { id: 'c', nome: 'Lumiar', fuso: 'America/Sao_Paulo' }, usuario: { id: 'u', nome: 'Dra. Marina', profissional_id: 'marina' } } as unknown as Eu;
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
});

it.each([['o atestado', Papel, doc], ['a receita', Remedios, receita]] as const)('%s da consulta aberta volta para ela num toque, sem PIN', async (_, Tela, inicial) => {
  const foi = vi.spyOn(rota, 'vai').mockImplementation(() => {});
  tela = mount(Tela as typeof Papel, { target: document.body, props: { inicial: inicial as Documento } });
  (await acha(/^Pront[oa], voltar à consulta$/)).click();
  await vi.waitFor(() => expect(foi).toHaveBeenCalledWith('/atendimento/a1', true));
  expect(document.querySelector('[role=dialog]')).toBeNull();
  await acha(/^(Emitir|Assinar) agora$/);
});
it('consulta já encerrada não tem PIN depois: o papel se assina ali', async () => {
  V.situacao = 'encerrado';
  tela = mount(Papel, { target: document.body, props: { inicial: doc } });
  await acha(/^Emitir$/);
  await new Promise((ok) => setTimeout(ok, 30));
  flushSync();
  expect(document.body.textContent).not.toContain('voltar à consulta');
});
it('o CID entra no mesmo PIN, depois de a pessoa autorizar', async () => {
  const p = $state({ a, quantos: 0, lendo: true, onabre: () => {}, onalergia: async () => {} });
  tela = mount(Saida, { target: document.body, props: p });
  const caixa = await vi.waitFor(() => { flushSync(); const c = [...document.querySelectorAll('label')].find((x) => x.textContent.includes('Nair autorizou'))?.querySelector('input'); if (!c) throw new Error(document.body.textContent); return c; });
  expect(p.quantos, 'sem perguntar, não sai').toBe(0);
  caixa.click();
  flushSync();
  expect(p.quantos).toBe(1);
  await (tela as unknown as { assina: (pin: string) => Promise<number> }).assina('2468');
  expect(pede.mock.calls.at(-1)).toEqual(['POST', '/assinar-lote', { pin: '2468', itens: [expect.objectContaining({ id: 'd1', cid_autorizado: true })] }, { repete: true }]);
});
