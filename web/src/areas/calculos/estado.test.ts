import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const guarda = new Map<string, string>();
const pedidos: unknown[] = [];
beforeEach(() => {
  vi.resetModules();
  guarda.clear();
  pedidos.length = 0;
  vi.stubGlobal('document', { addEventListener: () => {}, hidden: false, title: '' });
  vi.stubGlobal('addEventListener', () => {});
  vi.stubGlobal('location', { pathname: '/', search: '' });
  vi.stubGlobal('sessionStorage', { getItem: (k: string) => guarda.get(k) ?? null, setItem: (k: string, v: string) => void guarda.set(k, v), removeItem: (k: string) => void guarda.delete(k) });
  vi.stubGlobal('fetch', (_: string, i: RequestInit) => {
    pedidos.push(i.body ? JSON.parse(String(i.body)) : null);
    return Promise.resolve(new Response(JSON.stringify({ contas: [], fora: {} })));
  });
});
afterEach(() => void vi.unstubAllGlobals());

it('a gestação que terminou continua terminada depois de recarregar a página', async () => {
  const texto = [{ campo: 'dum', valor: '2026-08-10', de: 0, ate: 9, chama: ['gestacao'] }];
  const { Contas } = await import('./estado.svelte');
  const antes = new Contas('p1');
  antes.doTexto(texto);
  expect(antes.ditos).toEqual({ dum: '2026-08-10' });
  await antes.guarda(new Map([['gestacao', { terminou: '2026-12-20' }]]), null);
  expect(antes.ditos).toEqual({});
  antes.larga();

  const depois = new Contas('p1');
  depois.doTexto(texto);
  expect(depois.ditos).toEqual({});
  await depois.le();
  expect(pedidos.at(-1)).toBeNull();
  depois.larga();
  // De outra pessoa, nada vem junto.
  const outra = new Contas('p2');
  outra.doTexto(texto);
  expect(outra.ditos).toEqual({ dum: '2026-08-10' });
  outra.larga();
});
