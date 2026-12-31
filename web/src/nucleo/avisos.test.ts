import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { avisos } from './avisos.svelte';

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

it('recado que está saindo sai, mesmo com o mouse em cima: invisível, ele engolia o clique do botão de baixo', () => {
  avisos.mostra('Marcado');
  avisos.fecha();
  avisos.segura();
  vi.advanceTimersByTime(200);
  expect(avisos.atual).toBeNull();
});
it('o mouse que sai de cima não segura o recado por mais uns segundos', () => {
  avisos.mostra('Marcado');
  avisos.fecha();
  avisos.segue();
  vi.advanceTimersByTime(200);
  expect(avisos.atual).toBeNull();
});
it('o mouse em cima do recado inteiro o segura, e sair solta', () => {
  avisos.mostra('Marcado');
  avisos.segura();
  vi.advanceTimersByTime(20_000);
  expect(avisos.atual?.texto).toBe('Marcado');
  avisos.segue();
  vi.advanceTimersByTime(5200);
  expect(avisos.atual).toBeNull();
});
