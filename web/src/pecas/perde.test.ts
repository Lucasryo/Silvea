// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';
import PopTrata from '../relatorios/PopTrata.svelte';

/** Esc e clique fora não podem jogar fora o que a pessoa escreveu na janela. */
let janela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
});
const o = { id: 'o', nota: 4, texto: '', paciente: 'Nair Coelho', profissional: 'Dra. Marina', telefone: null, versao: 1 };
function abre(): { fechou: ReturnType<typeof vi.fn>; campo: HTMLTextAreaElement; esc: () => void } {
  const fechou = vi.fn();
  janela = mount(PopTrata, { target: document.body, props: { o: o as never, de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: fechou, onmudou: () => {} } });
  flushSync();
  const campo = document.querySelector('textarea')!;
  campo.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
  return { fechou, campo, esc: () => { document.querySelector('dialog')!.dispatchEvent(new Event('cancel', { cancelable: true })); flushSync(); } };
}
const escreve = (c: HTMLTextAreaElement, t: string): void => { c.value = t; c.dispatchEvent(new Event('input', { bubbles: true })); flushSync(); };
const botao = (t: string): HTMLButtonElement | undefined => [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === t);

it('com texto escrito, Esc pergunta antes de fechar, e dá para continuar de onde parou', async () => {
  const { fechou, campo, esc } = abre();
  escreve(campo, 'Liguei e combinamos uma consulta nova na terça.');
  esc();
  await new Promise((r) => setTimeout(r, 200));
  expect(fechou).not.toHaveBeenCalled();
  botao('Continuar escrevendo')!.click();
  flushSync();
  expect(botao('Continuar escrevendo')).toBeUndefined();
  expect(campo.value).toContain('combinamos');
  esc();
  botao('Fechar assim mesmo')!.click();
  await vi.waitFor(() => expect(fechou).toHaveBeenCalledOnce());
});
it('sem nada escrito, fecha na hora', async () => {
  const { fechou, esc } = abre();
  esc();
  await vi.waitFor(() => expect(fechou).toHaveBeenCalledOnce());
});
