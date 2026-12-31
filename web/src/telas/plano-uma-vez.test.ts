// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import PlanoAlimentar from './PlanoAlimentar.svelte';

/** A cozinha da clínica pede cada lista uma vez só ao abrir. */
vi.mock('../areas/nutricao/Mesa.svelte', () => ({ default: () => {} }));
const LISTAS = ['/modelos-alimentares', '/planos-alimentares', '/receitas-de-cozinha'];
let foram: string[];
let cai: boolean;
let janela: Record<string, unknown> | undefined;
const abre = (permissoes: string[]): void => {
  sessao.eu = { permissoes, modulos: [], usuario: { id: 'u', profissional_id: 'eu' } } as unknown as Eu;
  janela = mount(PlanoAlimentar, { target: document.body });
  flushSync();
};
const chegou = (): Promise<void> => vi.waitFor(() => expect(document.body.textContent).toContain('Aqui ficam as receitas'));

beforeEach(() => {
  foram = [];
  cai = false;
  rota.vai('/plano', true);
  vi.stubGlobal('fetch', async (u: string) => {
    foram.push(u.replace('/api/v1', ''));
    return cai ? new Response('{"erro":{"codigo":"interno","mensagem":"Algo falhou aqui."}}', { status: 500 }) : new Response('{"itens":[]}');
  });
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('quem edita abre com três pedidos, e quem só lê com dois', async () => {
  abre(['EditarProntuario']);
  await chegou();
  expect(foram.toSorted()).toEqual(LISTAS);
  await unmount(janela!);
  foram = [];
  abre([]);
  await chegou();
  expect(foram.toSorted()).toEqual(LISTAS.slice(1));
});
it('vindo de um plano aberto, as listas chegam na volta', async () => {
  rota.vai('/plano/p1', true);
  abre(['EditarProntuario']);
  expect(foram).toEqual([]);
  rota.vai('/plano', true);
  flushSync();
  await chegou();
  expect(foram.toSorted()).toEqual(LISTAS);
});
it('falhou: diz, não insiste sozinha, e Tentar de novo traz', async () => {
  cai = true;
  abre(['EditarProntuario']);
  await vi.waitFor(() => expect(document.querySelector('[role="alert"]')).toBeTruthy());
  flushSync();
  expect(foram).toHaveLength(3);
  cai = false;
  [...document.querySelectorAll('button')].find((b) => b.textContent === 'Tentar de novo')!.click();
  await chegou();
  expect(foram).toHaveLength(6);
});
