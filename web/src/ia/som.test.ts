import { describe, expect, it } from 'vitest';
import { Cortador, HZ, Reduz, wav } from './som';

const fala = (s: number): Float32Array => new Float32Array(s * HZ).fill(0.2);
const cala = (s: number): Float32Array => new Float32Array(s * HZ);

describe('som', () => {
  it('48 kHz vira 16 kHz sem perder amostra entre blocos', () => {
    const r = new Reduz(48_000);
    let n = 0;
    for (let i = 0; i < 10; i++) n += r.bloco(new Float32Array(1000).fill(0.5)).length;
    expect(n).toBe(3333);
    const q = new Reduz(44_100);
    let m = 0;
    for (let i = 0; i < 441; i++) m += q.bloco(new Float32Array(100)).length;
    expect(Math.abs(m - HZ)).toBeLessThan(3);
  });
  it('corta no silêncio depois de oito segundos', () => {
    const c = new Cortador();
    for (let i = 0; i < 9; i++) expect(c.poe(fala(1))).toBeNull();
    const p = c.poe(cala(0.5));
    expect(p?.de_ms).toBe(0);
    expect(p?.som.length).toBe(9.5 * HZ);
    c.poe(fala(1));
    expect(c.fecha()?.de_ms).toBe(9500);
  });
  it('fala sem pausa corta antes do limite do servidor', () => {
    const c = new Cortador();
    let p = null;
    for (let i = 0; !p; i++) p = c.poe(fala(0.1));
    expect(wav(p.som).byteLength).toBeLessThanOrEqual(500_000);
  });
  it('só silêncio não sai daqui, e o relógio continua certo', () => {
    const c = new Cortador();
    for (let i = 0; i < 8; i++) expect(c.poe(cala(1))).toBeNull();
    c.poe(fala(1));
    expect(c.fecha()?.de_ms).toBe(8000);
  });
  it('o cabeçalho é o que o servidor confere', () => {
    const v = new DataView(wav(new Float32Array(2)));
    expect([v.getUint32(24, true), v.getUint16(22, true), v.getUint16(34, true), v.byteLength]).toEqual([16_000, 1, 16, 48]);
  });
});
