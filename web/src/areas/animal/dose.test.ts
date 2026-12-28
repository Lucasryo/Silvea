// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import Dose from './Dose.svelte';

/** A conta da dose com toque de verdade: o que vai para o servidor é o comprimido inteiro, como está no nome. */
let pediu: Record<string, unknown>[];
let peca: Record<string, unknown> | undefined;
let usou: string[];
const campo = (rotulo: string): HTMLInputElement => [...document.querySelectorAll('label')].find((l) => l.textContent.startsWith(rotulo))!.querySelector('input')!;
function escreve(rotulo: string, v: string): void {
  const c = campo(rotulo);
  c.value = v;
  c.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}
function abre(remedio: string): void {
  peca = mount(Dose, { target: document.body, props: { paciente: 'thor', remedio, unidade: 'comprimido', onusa: (d: string) => usou.push(d) } });
  flushSync();
  document.querySelector('button')!.click();
  flushSync();
}
const ultimo = (n: number): Promise<Record<string, unknown>> => vi.waitUntil(() => pediu.length >= n && pediu.at(-1), { timeout: 5_000 });

beforeEach(() => {
  pediu = [];
  usou = [];
  vi.stubGlobal('fetch', async (_: string, o?: RequestInit) => {
    const diz = (v: unknown): Response => new Response(JSON.stringify(v), { headers: { 'content-type': 'application/json' } });
    if (o?.method !== 'POST') return diz({ peso: null });
    const c = JSON.parse(String(o.body)) as { peso_kg: number; dose_mg_kg: number; mg_por_comprimido?: number };
    pediu.push(c);
    const mg = c.peso_kg * c.dose_mg_kg;
    return diz({ mg, comprimidos: c.mg_por_comprimido ? mg / c.mg_por_comprimido : null, conta: '' });
  });
});
afterEach(() => {
  if (peca) void unmount(peca);
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('Mesalazina 1.200 mg entra como 1.200, e 600 mg dão meio comprimido', async () => {
  abre('Mesalazina 1.200 mg, liberação prolongada');
  expect(campo('Comprimido, mg').value).toBe('1.200');
  escreve('Peso, kg', '12');
  escreve('Dose, mg/kg', '50');
  expect(await ultimo(1)).toEqual({ peso_kg: 12, dose_mg_kg: 50, mg_por_comprimido: 1200 });
  const b = await vi.waitUntil(() => [...document.querySelectorAll('button')].find((x) => x.textContent.startsWith('Usar')), { timeout: 5_000 });
  b.click();
  expect(usou).toEqual(['0,5 comprimido']);
});

it('escrever 1.000 vale mil, e 4.5 kg continua quatro e meio', async () => {
  abre('Remédio escrito à mão');
  expect(campo('Comprimido, mg').value).toBe('');
  escreve('Peso, kg', '4.5');
  escreve('Dose, mg/kg', '20');
  escreve('Comprimido, mg', '1.000');
  expect(await ultimo(1)).toEqual({ peso_kg: 4.5, dose_mg_kg: 20, mg_por_comprimido: 1000 });
});
