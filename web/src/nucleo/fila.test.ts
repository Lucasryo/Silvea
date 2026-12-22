import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CALMA, Fila, type EstadoFila } from './fila';

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());

function monta(manda: (d: string, v: number) => Promise<{ versao: number }>) {
  const estados: EstadoFila[] = [];
  let guardado: string | null = null;
  const fila = new Fila<string>(1, {
    manda,
    entende: (e) => (e === 'velha' ? 'conflito' : e === 'nao' ? 'recusado' : 'repete'),
    muda: (e) => estados.push(e),
    guarda: { le: () => guardado, poe: (v) => (guardado = v), tira: () => (guardado = null) },
    sorte: () => 0,
  });
  return { fila, estados, guardado: () => guardado };
}

describe('fila de salvamento', () => {
  it('espera parar de digitar e manda uma vez só', async () => {
    const manda = vi.fn(async (_d: string, v: number) => ({ versao: v + 1 }));
    const { fila, guardado } = monta(manda);
    fila.poe('a');
    await vi.advanceTimersByTimeAsync(CALMA - 1);
    fila.poe('ab');
    await vi.advanceTimersByTimeAsync(CALMA - 1);
    expect(manda).not.toHaveBeenCalled();
    expect(guardado()).toBe('ab');
    await vi.advanceTimersByTimeAsync(1);
    expect(manda.mock.calls).toEqual([['ab', 1]]);
    expect(fila.versao).toBe(2);
    expect(guardado()).toBeNull();
    expect(fila.estado).toBe('salvo');
  });

  it('nunca tem dois pedidos ao mesmo tempo e usa a versão nova no seguinte', async () => {
    let solta: (v: { versao: number }) => void = () => {};
    const manda = vi.fn((_d: string, _v: number) => new Promise<{ versao: number }>((ok) => (solta = ok)));
    const { fila } = monta(manda);
    fila.poe('um');
    await vi.advanceTimersByTimeAsync(CALMA);
    fila.poe('dois');
    await vi.advanceTimersByTimeAsync(CALMA * 5);
    expect(manda).toHaveBeenCalledTimes(1);
    solta({ versao: 7 });
    await vi.advanceTimersByTimeAsync(CALMA);
    expect(manda.mock.calls[1]).toEqual(['dois', 7]);
  });

  it('sem rede guarda, repete com espera e não perde o que veio depois', async () => {
    let cai = true;
    const manda = vi.fn(async (_d: string, v: number) => {
      if (cai) throw 'rede';
      return { versao: v + 1 };
    });
    const { fila, estados, guardado } = monta(manda);
    fila.poe('a');
    await vi.advanceTimersByTimeAsync(CALMA);
    expect(fila.estado).toBe('sem_conexao');
    fila.poe('a novo');
    expect(guardado()).toBe('a novo');
    await vi.advanceTimersByTimeAsync(700);
    expect(manda).toHaveBeenCalledTimes(1);
    cai = false;
    await vi.advanceTimersByTimeAsync(10_000);
    expect(manda.mock.lastCall).toEqual(['a novo', 1]);
    expect(estados.at(-1)).toBe('salvo');
    expect(fila.pendente).toBe(false);
  });

  it('versão antiga para tudo e não apaga a cópia até a pessoa escolher', async () => {
    const manda = vi.fn(async (_d: string, v: number) => {
      if (v < 5) throw 'velha';
      return { versao: v + 1 };
    });
    const { fila, guardado } = monta(manda);
    fila.poe('meu');
    await vi.advanceTimersByTimeAsync(CALMA);
    fila.poe('meu texto');
    await vi.advanceTimersByTimeAsync(60_000);
    expect(manda).toHaveBeenCalledTimes(1);
    expect(fila.estado).toBe('conflito');
    expect(guardado()).toBe('meu texto');
    fila.resolve(5, 'meu texto');
    await vi.advanceTimersByTimeAsync(CALMA);
    expect(manda.mock.lastCall).toEqual(['meu texto', 5]);
    expect(guardado()).toBeNull();
  });

  it('esvaziar manda na hora', async () => {
    const manda = vi.fn(async (_d: string, v: number) => ({ versao: v + 1 }));
    const { fila } = monta(manda);
    fila.poe('x');
    expect(await fila.esvazia()).toBe(true);
    expect(manda).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(5000);
    expect(manda).toHaveBeenCalledTimes(1);
  });
});
