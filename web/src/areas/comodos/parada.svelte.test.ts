// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';
import Casa3D from './Casa3D.svelte';
import type { ComodoId } from './regra';

let peca: Record<string, unknown> | null = null;
afterEach(async () => {
  if (peca) await unmount(peca);
  peca = null;
  vi.useRealTimers();
});
/** Quantos quadros a casa pede em um segundo. */
function quadros(): number {
  let n = 0;
  for (let i = 0; i < 60; i++) {
    flushSync();
    n += vi.getTimerCount();
    vi.advanceTimersByTime(17);
  }
  return n;
}

it('a casa chega ao cômodo e para de desenhar', () => {
  vi.useFakeTimers({ toFake: ['requestAnimationFrame', 'cancelAnimationFrame', 'performance'] });
  const props = $state<{ itens: []; vez: ComodoId | null; onvez: () => void }>({ itens: [], vez: null, onvez: () => {} });
  peca = mount(Casa3D, { target: document.body, props });
  quadros();
  expect(quadros()).toBe(0);
  props.vez = 'sala';
  expect(quadros()).toBeGreaterThan(10);
  expect(quadros()).toBe(0);
});
