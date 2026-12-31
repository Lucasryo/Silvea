// @vitest-environment happy-dom
import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le } = vi.hoisted(() => ({ le: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le }));

import type { Registro } from './console';
import Erros from './Erros.svelte';
import Registros from './Registros.svelte';

/** O que o console pede ao servidor enquanto a pessoa escreve, e enquanto olha ao vivo uma lista vazia. */
let tela: Record<string, unknown> | undefined;
const passa = async (ms: number): Promise<void> => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
async function abre<P extends object>(peca: Component<P>, props: P): Promise<void> {
  tela = mount(peca as Component, { target: document.body, props: props as Record<string, unknown> });
  flushSync();
  await passa(0);
}
const pedidos = (): URLSearchParams[] => le.mock.calls.map((c) => new URLSearchParams((c[0] as string).split('?')[1]));
const texto = (): string => document.body.textContent.replace(/\s+/g, ' ');
async function escreve(t: string): Promise<void> {
  const i = document.querySelector('input')!;
  i.value = t;
  i.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}

beforeEach(() => {
  vi.useFakeTimers();
  le.mockReset();
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  vi.useRealTimers();
});

const abreErros = (): Promise<void> => abre(Erros, { qual: null, eu: {} as never, planos: [] });
it('erros: uma palavra escrita sem parar é um pedido só, com ela inteira', async () => {
  le.mockImplementation(async () => ({ itens: [], somas: {} }));
  await abreErros();
  for (let n = 1; n <= 'agendamento'.length; n++) {
    await escreve('agendamento'.slice(0, n));
    await passa(120);
  }
  await passa(1000);
  expect(pedidos().map((p) => p.get('busca'))).toEqual([null, 'agendamento']);
  expect(texto()).toContain('Nenhum erro com "agendamento"');
  // O relógio continua, com a mesma palavra. Apagar tudo traz a lista de volta sem espera.
  await passa(30_000);
  expect(pedidos().at(-1)!.get('busca')).toBe('agendamento');
  await escreve('');
  await passa(0);
  expect([le.mock.calls.length, pedidos().at(-1)!.get('busca')]).toEqual([4, null]);
});
it('erros: a resposta da palavra de antes não aparece no lugar da nova', async () => {
  const soltas: ((v: unknown) => void)[] = [];
  le.mockImplementation(() => new Promise((ok) => soltas.push(ok)));
  await abreErros();
  await escreve('agenda');
  await passa(300);
  soltas[1]!({ itens: [], somas: { aberto: 2 } });
  soltas[0]!({ itens: [], somas: { aberto: 77 } });
  await passa(0);
  expect([texto().includes('77'), texto().includes('Nenhum erro com "agenda"')]).toEqual([false, true]);
});

const DE = '2026-12-20T13:20:00.123456789Z';
const linha = (id: string, em: string): Registro => ({ id, em, nivel: 'erro', servidor: 's1', versao: 'v1', metodo: 'GET', rota: `/rota-${id}`, status: 500, ms: 12, codigo: null, texto: null, aparelho: null, origem: null, erro_id: null, clinica: null }) as unknown as Registro;
const aoVivo = async (): Promise<void> => {
  [...document.querySelectorAll('button')].find((b) => b.textContent.includes('Ver ao vivo'))!.click();
  await passa(0);
};
it('registros ao vivo com a lista vazia: pede só o que chegou, nunca o gráfico e as opções de novo', async () => {
  let chegou: Registro[] = [];
  // O servidor só refaz o gráfico e as opções quando não vem `depois`.
  le.mockImplementation(async (u: string) => ({ itens: chegou, cursor: null, topo: chegou.length ? `${chegou[0]!.em}_${chegou[0]!.id}` : null, ...(!u.includes('depois=') && { pilhas: [], de: DE, ate: DE, pedacos: 60, opcoes: { rota: [], clinica: [], codigo: [], servidor: [], versao: [], aparelho: [] } }) }));
  await abre(Registros, { qual: 'nivel=erro' });
  await aoVivo();
  await passa(60_000);
  const inteiros = pedidos().filter((p) => !p.has('depois'));
  expect([le.mock.calls.length, inteiros.length]).toEqual([26, 1]);
  // Desde o começo do que a pessoa já viu vazio: nada que chegou no meio se perde.
  expect(pedidos().at(-1)!.get('depois')).toBe(`${DE}_00000000-0000-0000-0000-000000000000`);
  chegou = [linha('r1', '2026-12-21T13:20:00Z')];
  await passa(2500);
  expect(texto()).toContain('/rota-r1');
  chegou = [];
  await passa(2500);
  expect([pedidos().at(-1)!.get('depois'), texto().includes('/rota-r1')]).toEqual(['2026-12-21T13:20:00Z_r1', true]);
});
