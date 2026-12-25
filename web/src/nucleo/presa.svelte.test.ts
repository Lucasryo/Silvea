import { flushSync } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { ErroApi } from './api';
import { presa, type Presa } from './presa.svelte';

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());
function monta(faz: (p: Presa) => void): void {
  const tira = $effect.root(() => faz(presa()));
  tira();
}
const presoPor = (s: number): ErroApi => new ErroApi(429, 'muitas_tentativas', 'Muitas tentativas.', s);

it('conta pelo relógio, mesmo com a aba dormindo', () => {
  monta((p) => {
    expect(p.pega(presoPor(19_200))).toBe(true);
    flushSync();
    expect(p.diz).toBe('5 horas e 20 minutos');
    // A aba ficou atrás por uma hora: um passo só, e a conta já está certa.
    vi.setSystemTime(Date.now() + 3_600_000);
    vi.advanceTimersByTime(1000);
    expect(p.diz).toBe('4 horas e 20 minutos');
    vi.advanceTimersByTime(4 * 3_600_000 + 20 * 60_000);
    expect(p.falta).toBe(0);
  });
});
it('só para com o recado de espera, e solta quando o PIN troca', () => {
  monta((p) => {
    expect([p.pega(new ErroApi(422, 'pin_errado', 'O PIN não confere.')), p.pega(presoPor(0)), p.falta]).toEqual([false, false, 0]);
    p.pega(presoPor(300));
    expect(p.falta).toBe(300);
    p.solta();
    expect(p.falta).toBe(0);
  });
});
