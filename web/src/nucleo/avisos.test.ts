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
it('o passo cujo resultado já abriu na tela não ganha recado: no celular ele cobria os botões do pé', () => {
  avisos.fecha();
  vi.advanceTimersByTime(20_000);
  avisos.oferece('Receita começada', () => undefined);
  avisos.naTela();
  vi.advanceTimersByTime(1000);
  expect(avisos.atual).toBeNull();
  avisos.mostra('Salvo');
  expect(avisos.atual?.acao, 'nem empresta o Desfazer ao próximo recado').toBeUndefined();
});
