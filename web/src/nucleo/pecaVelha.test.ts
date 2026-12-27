import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { recarrega } from './pecaVelha';

const poe = (rede: boolean, responde: () => Promise<{ ok: boolean }>): void => {
  vi.stubGlobal('navigator', { onLine: rede });
  vi.stubGlobal('fetch', vi.fn(responde));
};
describe('a peça que não veio', () => {
  beforeEach(() => {
    const m = new Map<string, string>();
    vi.stubGlobal('sessionStorage', { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) });
  });
  afterEach(() => vi.unstubAllGlobals());
  it('versão nova no servidor: recarrega uma vez, e não entra em laço', async () => {
    poe(true, async () => ({ ok: true }));
    const vai = vi.fn();
    expect([await recarrega(100_000, '/', vai), await recarrega(120_000, '/', vai), await recarrega(161_000, '/', vai)]).toEqual([true, false, true]);
    expect(vai).toHaveBeenCalledTimes(2);
  });
  it('sem internet ou com o servidor fora, a tela aberta fica', async () => {
    const vai = vi.fn();
    poe(false, async () => ({ ok: true }));
    expect(await recarrega(100_000, '/', vai)).toBe(false);
    poe(true, async () => { throw new TypeError('sem rede'); });
    expect(await recarrega(100_000, '/', vai)).toBe(false);
    poe(true, async () => ({ ok: false }));
    expect(await recarrega(100_000, '/', vai)).toBe(false);
    expect(vai).not.toHaveBeenCalled();
  });
});
