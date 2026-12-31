import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Estudo, Imagem } from './tipos';
import { Vista } from './vista.svelte';

/** Rolar uma tomografia: só a fatia que está na tela desce, e a que ficou para trás não mexe em nada. */
const LADO = 4, BYTES = LADO * LADO * 2;
const fatia = (n: number): Imagem => ({ id: `i${n}`, numero: n, formato: 'dicom', quadros: 1, tamanho: BYTES, nome: null, dados: { linhas: LADO, colunas: LADO, amostras: 1, bits: 16, guardados: 12, alto: 11, foto: 'MONOCHROME2', sintaxe: '1.2.840.10008.1.2.1', pixels: [0, BYTES], janelas: [[2048, 4096]] } });
interface Ida { id: string; chega: () => void; largada: boolean }
let idas: Ida[];
const espera = async (): Promise<void> => {
  for (let i = 0; i < 10; i++) await new Promise((ok) => setTimeout(ok, 0));
};
const descendo = (): string[] => idas.filter((x) => !x.largada).map((x) => x.id);

beforeEach(() => {
  idas = [];
  vi.stubGlobal('cancelAnimationFrame', () => {});
  vi.stubGlobal('fetch', (u: string, o?: RequestInit) => new Promise<Response>((ok, nao) => {
    const x: Ida = { id: /instancias\/(\w+)\//.exec(u)![1]!, largada: false, chega: () => ok(new Response(new Uint8Array(BYTES))) };
    idas.push(x);
    o?.signal?.addEventListener('abort', () => {
      x.largada = true;
      nao(new DOMException('', 'AbortError'));
    });
  }));
});
afterEach(() => vi.unstubAllGlobals());

it('quarenta fatias roladas: desce uma, e a tela mostra essa sem recado de erro', async () => {
  const v = new Vista({ id: 'e', series: [{ id: 's', imagens: Array.from({ length: 200 }, (_, n) => fatia(n)) }] } as unknown as Estudo);
  for (let i = 0; i < 40; i++) v.passa(1);
  await espera();
  expect(descendo()).toEqual(['i40']);
  expect(v.erro).toBe('');
  idas.at(-1)!.chega();
  await espera();
  expect([v.i, v.atual?.w, v.erro]).toEqual([40, LADO, '']);
  v.larga();
});
