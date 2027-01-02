// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { itemDe } from './frase';
import Remedio from './Remedio.svelte';

/** Trocar o remédio mantém a linha aberta: a conta da dose recomeça com os números do remédio novo. */
const linha = (nome: string): object => ({ ...itemDe({ id: 'm1', nome, unidade: 'comprimido', tipo: 'simples' }, ''), chave: 'l1', total: 0 });
const nada = (): void => {};
const achaCampo = (): HTMLInputElement | null | undefined => [...document.querySelectorAll('label')].find((l) => l.textContent.startsWith('Comprimido, mg'))?.querySelector('input');
const botao = (t: string): HTMLButtonElement | undefined => [...document.querySelectorAll('button')].find((b) => b.textContent.startsWith(t));
let peca: Record<string, unknown> | undefined;

beforeEach(() => {
  Element.prototype.animate ??= (() => ({ cancel: nada, finished: Promise.resolve(), onfinish: null })) as unknown as Element['animate'];
  vi.stubGlobal('fetch', async () => new Response('{"peso":null}', { headers: { 'content-type': 'application/json' } }));
});
afterEach(() => {
  if (peca) void unmount(peca);
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('a conta não fica com os miligramas do remédio de antes', async () => {
  const props = $state({ x: linha('Azitromicina 500 mg'), n: 0, aberto: true, leitura: false, avisos: [], onabre: nada, onescreve: nada, ontoca: nada, onobserva: nada, desconhecido: false, falta: undefined, onconta: nada, onajusta: nada, ontroca: nada, ontira: nada, animal: 'thor' });
  peca = mount(Remedio, { target: document.body, props: props as never });
  const abre = async (): Promise<void> => {
    (await vi.waitUntil(() => botao('Fazer a conta'), { timeout: 10_000 })).click();
    flushSync();
  };
  await abre();
  expect(achaCampo()!.value).toBe('500');
  props.x = linha('Cefalexina 1.000 mg');
  flushSync();
  if (!achaCampo()) await abre();
  expect(achaCampo()!.value).toBe('1.000');
  props.x = linha('Amoxicilina com clavulanato 500 mg + 125 mg');
  flushSync();
  if (!achaCampo()) await abre();
  expect(achaCampo()!.value).toBe('');
  expect(document.querySelectorAll('[role=radiogroup][aria-labelledby] [role=radio]')).toHaveLength(2);
});
