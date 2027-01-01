// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';
import AchaRemedio from './AchaRemedio.svelte';

/** A marca que junta vários componentes: ou o catálogo tem todos num remédio só, ou a pessoa escreve à mão. Nunca um componente sozinho. */
let peca: Record<string, unknown> | undefined;
afterEach(() => {
  if (peca) void unmount(peca);
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});
it('marca sem remédio igual no catálogo: diz o que ela leva e oferece escrever o nome à mão', async () => {
  const marca = { nome: 'Dorflex', substancias: ['dipirona', 'orfenadrina', 'cafeína'] };
  vi.stubGlobal('fetch', async () => new Response(JSON.stringify({ itens: [], marca }), { headers: { 'content-type': 'application/json' } }));
  const veio: unknown[] = [];
  peca = mount(AchaRemedio, { target: document.body, props: { onescolhe: (m: unknown) => void veio.push(m) } });
  const campo = document.querySelector('input')!;
  campo.value = 'dorflex';
  campo.dispatchEvent(new Event('input', { bubbles: true }));
  await vi.waitUntil(() => document.body.textContent.includes('escreva à mão'), { timeout: 10_000 });
  flushSync();
  expect(document.body.textContent).toContain('Dorflex leva dipirona, orfenadrina e cafeína.');
  const opcoes = [...document.querySelectorAll<HTMLElement>('[role=option]:not([aria-disabled])')];
  expect(opcoes.map((o) => o.textContent)).toEqual(['Usar "dorflex"escrito à mão, com o nome da marca']);
  opcoes[0]!.click();
  // Ninguém disse a unidade: ela fica por dizer, e a receita pergunta. Nunca vira comprimido por falta de outra.
  expect(veio).toEqual([{ id: null, nome: 'Dorflex', unidade: '' }]);
});
