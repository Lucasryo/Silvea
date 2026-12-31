// @vitest-environment happy-dom
import { createRawSnippet, flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { avisos } from '../nucleo/avisos.svelte';
import Pop from './Pop.svelte';

/** Tocar fora da janela não leva embora o que a pessoa escreveu. */
let janela: Record<string, unknown> | undefined;
let fechou: ReturnType<typeof vi.fn>;
beforeEach(() => void vi.useFakeTimers());
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  avisos.atual = null;
  document.body.innerHTML = '';
  vi.useRealTimers();
});
const dlg = (): HTMLDialogElement => document.querySelector('dialog')!;
function abre(dentro: string): void {
  fechou = vi.fn();
  janela = mount(Pop, { target: document.body, props: { titulo: 'Nova ficha', onfecha: fechou as () => void, children: createRawSnippet(() => ({ render: () => `<div>${dentro}</div>` })) } });
  flushSync();
}
function escreve(v: string, onde = '[data-c]'): void {
  const c = dlg().querySelector<HTMLInputElement>(onde)!;
  c.focus();
  c.dispatchEvent(new Event('beforeinput', { bubbles: true }));
  c.value = v;
  c.dispatchEvent(new Event('input', { bubbles: true }));
}
const fora = (): void => {
  dlg().dispatchEvent(new Event('pointerdown', { bubbles: true }));
  vi.advanceTimersByTime(200);
};
it('sem nada escrito, tocar fora fecha como sempre', () => {
  abre('<form><input data-c value="Nair"></form>');
  fora();
  expect(fechou).toHaveBeenCalledTimes(1);
});
it('com texto, o primeiro toque fora pergunta e a janela fica; o segundo fecha', () => {
  abre('<form><input data-c></form>');
  escreve('Joaquim Inventado');
  fora();
  expect(fechou).not.toHaveBeenCalled();
  expect(avisos.atual?.texto).toBe('Você escreveu nesta janela. Fechar assim mesmo?');
  // O resto do clique duplo não é resposta.
  fora();
  expect(fechou).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1000);
  fora();
  expect(fechou).toHaveBeenCalledTimes(1);
  expect(avisos.saindo || !avisos.atual).toBe(true);
});
it('Esc também pergunta, e o botão do recado fecha', () => {
  abre('<form><textarea data-c></textarea></form>');
  escreve('Queixa');
  dlg().dispatchEvent(new Event('cancel', { cancelable: true }));
  vi.advanceTimersByTime(200);
  expect(fechou).not.toHaveBeenCalled();
  avisos.age();
  vi.advanceTimersByTime(200);
  expect(fechou).toHaveBeenCalledTimes(1);
});
it('busca, PIN, escolha e texto apagado não prendem ninguém', () => {
  abre('<form><input type="search" data-c><input type="password" id="p"><input id="a"></form>');
  escreve('Nair');
  escreve('2468', '#p');
  escreve('x', '#a');
  escreve('', '#a');
  fora();
  expect(fechou).toHaveBeenCalledTimes(1);
});
it('se o navegador fecha a janela sozinho, a tela fica sabendo', () => {
  abre('<form><input data-c></form>');
  escreve('Joaquim');
  dlg().close();
  dlg().dispatchEvent(new Event('close'));
  expect(fechou).toHaveBeenCalledTimes(1);
});
