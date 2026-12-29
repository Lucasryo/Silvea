// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';
import PopPeriodo from '../relatorios/PopPeriodo.svelte';
import { escorregou } from './duplo';

const de = { x: 0, y: 0, w: 0, h: 0 };
let janela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  vi.useRealTimers();
  document.body.innerHTML = '';
});
function aperta(alvo: Element, em: number, x = 100, y = 100): void {
  const e = new MouseEvent('pointerdown', { bubbles: true, cancelable: true, clientX: x, clientY: y });
  Object.defineProperty(e, 'timeStamp', { value: em });
  alvo.dispatchEvent(e);
  alvo.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, clientX: x, clientY: y, detail: 1 }));
}
function abre(): { botao: Element; onfecha: ReturnType<typeof vi.fn<() => void>>; onescolhe: ReturnType<typeof vi.fn<() => void>> } {
  const onfecha = vi.fn<() => void>(), onescolhe = vi.fn<() => void>();
  document.body.innerHTML = '<button id="b">Saiu</button>';
  janela = mount(PopPeriodo, { target: document.body, props: { p: { de: '2026-12-01', ate: '2026-12-20' }, de, onescolhe, onfecha } });
  flushSync();
  return { botao: document.getElementById('b')!, onfecha, onescolhe };
}
it('o segundo clique no fundo não fecha a janela que o primeiro abriu', async () => {
  const { botao, onfecha } = abre();
  aperta(botao, 1000);
  aperta(document.querySelector('dialog')!, 1180);
  await new Promise((r) => setTimeout(r, 200));
  expect(onfecha).not.toHaveBeenCalled();
  // Depois disso, tocar fora continua fechando.
  aperta(document.querySelector('dialog')!, 2000);
  await vi.waitFor(() => expect(onfecha).toHaveBeenCalledTimes(1));
});
it('nem aperta o botão que nasceu embaixo do mouse', async () => {
  const { botao, onfecha } = abre();
  const x = document.querySelector('dialog button[aria-label="Fechar"]')!;
  aperta(botao, 1000);
  aperta(x, 1150);
  aperta(x, 1300);
  await new Promise((r) => setTimeout(r, 200));
  expect(onfecha).not.toHaveBeenCalled();
});
it('clicar depressa no mesmo botão, ou em outro lugar, vale', () => {
  const a = {}, t = (em: number, alvo: unknown, x = 0) => ({ em, x, y: 0, alvo });
  expect(escorregou(t(0, a), t(150, a))).toBe(false);
  expect(escorregou(t(0, a), t(150, {}, 80))).toBe(false);
  expect(escorregou(t(0, a), t(700, {}))).toBe(false);
  expect(escorregou(null, t(0, a))).toBe(false);
  expect(escorregou(t(0, a), t(150, {}))).toBe(true);
});
