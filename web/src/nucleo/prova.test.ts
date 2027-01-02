import { expect, test } from 'vitest';
import { prova } from './prova.svelte';

test('o porquê que a tela já sabe chega escrito na janela, e sem ele ela vem em branco', () => {
  void prova.comPin(new Error('x'), () => Promise.resolve(1), 'Passa a atender na clínica');
  expect(prova.confirma?.porque).toBe('Passa a atender na clínica');
  prova.confirma = null;
  void prova.comPin(new Error('x'), () => Promise.resolve(1));
  expect(prova.confirma!.porque).toBe('');
  prova.confirma = null;
});

test('o pedido que parou na prova segue quando ela chega, e quem dispensou não vê a janela a cada tela', async () => {
  const [a, b] = [prova.aguarda(true), prova.aguarda(false)];
  expect(prova.quer).not.toBeNull();
  prova.fim(true);
  prova.quer = null;
  expect(await Promise.all([a, b])).toEqual([true, true]);

  const c = prova.aguarda(true);
  prova.quer = null;
  prova.fim(false);
  expect(await c).toBe(false);
  expect(await prova.aguarda(true)).toBe(false);
  expect(prova.quer, 'só ler não abre de novo').toBeNull();
  const d = prova.aguarda(false);
  expect(prova.quer, 'gravar abre').not.toBeNull();
  prova.fim(true);
  expect(await d).toBe(true);
  prova.quer = null;
});
