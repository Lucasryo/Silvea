// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le } = vi.hoisted(() => ({ le: vi.fn() }));
vi.mock('../../nucleo/api', async (o) => ({ ...(await o<object>()), le }));

import { sessao } from '../../nucleo/sessao.svelte';
import type { Eu } from '../../nucleo/tipos';
import { despensa } from './mesa.svelte';
import PopReceita from './PopReceita.svelte';
import type { Alimento, Cozinha } from './tipos';

const N = 12;
const comida = (i: number): Alimento => ({ id: `a${i}`, nome: `Comida ${i}`, grupo: 'Cereais', fonte: 'TACO', por_100g: { kcal: 100 }, medidas: [], proprio: false }) as unknown as Alimento;
const todas = Array.from({ length: N }, (_, i) => comida(i));
const receita = { id: 'r1', nome: 'Sopa da casa', rende: { porcoes: 4, gramas: null }, ingredientes: todas.map((a) => ({ alimento_id: a.id, nome: a.nome, gramas: 100, medida: null, quantidade: null })), alimentos: todas, preparo: '', minutos: null, alergenos: [], por_porcao: { kcal: 300 }, sem_dado: [], versao: 1 } as unknown as Cozinha;

let janela: Record<string, unknown> | undefined;
beforeEach(() => {
  vi.stubGlobal('scrollTo', () => {});
  despensa.clear();
  le.mockReset();
  le.mockImplementation(async (u: string) => (u.startsWith('/receitas-de-cozinha/') ? receita : { itens: todas.filter((a) => a.nome.toLowerCase() === decodeURIComponent(u.split('busca=')[1]!)) }));
  sessao.eu = { usuario: { id: 'u' }, clinica: { fuso: 'America/Sao_Paulo' }, modulos: [], permissoes: ['EditarProntuario'] } as unknown as Eu;
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('a receita abre com a conta inteira num pedido só', async () => {
  janela = mount(PopReceita, { target: document.body, props: { id: 'r1', de: undefined as never, onfecha: () => {} } });
  // Doze de 100 kcal em quatro porções.
  await vi.waitUntil(() => { flushSync(); return document.querySelector('aside .valor')?.textContent.startsWith('300'); });
  expect(le.mock.calls.map(([u]) => u as string)).toEqual(['/receitas-de-cozinha/r1']);
});
