// @vitest-environment happy-dom
import { readFileSync } from 'node:fs';
import { afterEach, expect, it, vi } from 'vitest';
import type { Ponto } from '../../../corpo/dados';
import { Cena } from './cena';
import { LUGARES, pontoDaRegiao } from './dados';
import * as modelo from './modelo';

vi.mock('./modelo', async (original) => {
  const m = await original<typeof modelo>();
  const b = readFileSync(`${import.meta.dirname}/modelo/cao-pele.bin`);
  const pele = m.monta(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer);
  return { ...m, perto: vi.fn(m.perto), busca: () => Promise.resolve(pele) };
});
afterEach(() => vi.useRealTimers());

it('girar e engordar com dez achados não procura de novo na pele inteira', async () => {
  vi.useFakeTimers({ toFake: ['requestAnimationFrame', 'cancelAnimationFrame', 'performance'] });
  // Uma placa de vídeo que aceita tudo e não desenha nada.
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(new Proxy({}, { get: () => () => 1 }) as never);
  const dez = LUGARES.cao.slice(0, 10).map((l) => pontoDaRegiao('cao', l[0], 'esquerdo') as Ponto);
  let postos: ({ x: number; y: number } | null)[] = [];
  const cena = new Cena('cao', { toque: () => {}, orgao: () => {}, sobre: () => {}, quadro: () => (postos = [...dez.map((p) => cena.naTela(p)), cena.pega()]) });
  Object.defineProperties(cena.tela, { clientWidth: { value: 640 }, clientHeight: { value: 380 } });
  await cena.liga(5, 0);
  vi.advanceTimersByTime(5000);
  const [ideal, procuras] = [postos, vi.mocked(modelo.perto).mock.calls.length];
  expect(ideal.every(Boolean)).toBe(true);
  cena.nota(9);
  vi.advanceTimersByTime(5000);
  // O corpo mudou, e a etiqueta foi junto.
  expect(postos).not.toEqual(ideal);
  cena.vira(1);
  vi.advanceTimersByTime(5000);
  expect(vi.mocked(modelo.perto).mock.calls.length).toBe(procuras);
});
