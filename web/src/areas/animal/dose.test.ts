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
function abre(remedio: string, unidade = 'comprimido'): void {
  peca = mount(Dose, { target: document.body, props: { paciente: 'thor', remedio, unidade, onusa: (d: string) => usou.push(d) } });
  flushSync();
  document.querySelector('button')!.click();
  flushSync();
}
const opcoes = (): HTMLButtonElement[] => [...document.querySelectorAll<HTMLButtonElement>('[role=radio]')];
const usa = (): HTMLButtonElement | undefined => [...document.querySelectorAll('button')].find((x) => x.textContent.startsWith('Usar'));
function toca(i: number): void {
  opcoes()[i]!.click();
  flushSync();
}
const ultimo = (n: number): Promise<Record<string, unknown>> => vi.waitUntil(() => pediu.length >= n && pediu.at(-1), { timeout: 5_000 });

beforeEach(() => {
  pediu = [];
  usou = [];
  vi.stubGlobal('fetch', async (_: string, o?: RequestInit) => {
    const diz = (v: unknown): Response => new Response(JSON.stringify(v), { headers: { 'content-type': 'application/json' } });
    if (o?.method !== 'POST') return diz({ peso: null });
    const c = JSON.parse(String(o.body)) as { peso_kg: number; dose_mg_kg: number; mg_por_comprimido?: number; concentracao_mg_ml?: number };
    pediu.push(c);
    const mg = c.peso_kg * c.dose_mg_kg;
    return diz({ mg, comprimidos: c.mg_por_comprimido ? mg / c.mg_por_comprimido : null, ml: c.concentracao_mg_ml ? mg / c.concentracao_mg_ml : null, conta: '' });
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

it('com dois princípios o campo nasce vazio, e a conta usa o número do que a pessoa escolheu', async () => {
  abre('Amoxicilina com clavulanato 500 mg + 125 mg');
  expect(campo('Comprimido, mg').value).toBe('');
  expect(opcoes().map((b) => [b.textContent, b.getAttribute('aria-checked')])).toEqual([['Amoxicilina 500 mg', 'false'], ['Clavulanato 125 mg', 'false']]);
  escreve('Peso, kg', '10');
  escreve('Dose, mg/kg', '12,5');
  // Sem escolher, sai só a dose em mg: nada de comprimido para usar.
  expect(await ultimo(1)).toEqual({ peso_kg: 10, dose_mg_kg: 12.5 });
  await vi.waitUntil(() => document.querySelector('.sai'), { timeout: 5_000 });
  expect(usa()).toBeUndefined();
  toca(0);
  expect([campo('Comprimido, mg').value, campo('Comprimido, mg').parentElement!.querySelector('small')!.textContent]).toEqual(['500', 'Amoxicilina']);
  expect(await ultimo(2)).toEqual({ peso_kg: 10, dose_mg_kg: 12.5, mg_por_comprimido: 500 });
  expect((await vi.waitUntil(usa, { timeout: 5_000 })).textContent).toBe('Usar 0,25 comprimido');
  // Trocar de princípio tira o resultado do outro na hora.
  toca(1);
  expect(usa()).toBeUndefined();
  expect(await ultimo(3)).toEqual({ peso_kg: 10, dose_mg_kg: 12.5, mg_por_comprimido: 125 });
  expect(opcoes().map((b) => b.getAttribute('aria-checked'))).toEqual(['false', 'true']);
});

it('no líquido e com três princípios a escolha é a mesma, e número escrito à mão não fica com o nome de ninguém', async () => {
  abre('Amoxicilina com clavulanato 50 mg/ml + 12,5 mg/ml, suspensão', 'ml');
  expect(opcoes().map((b) => b.textContent)).toEqual(['Amoxicilina 50 mg/ml', 'Clavulanato 12,5 mg/ml']);
  toca(1);
  escreve('Peso, kg', '5');
  escreve('Dose, mg/kg', '5');
  expect(await ultimo(1)).toEqual({ peso_kg: 5, dose_mg_kg: 5, concentracao_mg_ml: 12.5 });
  escreve('Tem, mg/ml', '80');
  expect(opcoes().map((b) => b.getAttribute('aria-checked'))).toEqual(['false', 'false']);
  expect(campo('Tem, mg/ml').parentElement!.querySelector('small')!.textContent).toBe('escrito por você');
  void unmount(peca!);
  document.body.innerHTML = '';
  abre('Olmesartana com anlodipino e hidroclorotiazida 40 mg + 10 mg + 25 mg');
  expect(opcoes().map((b) => b.textContent)).toEqual(['Olmesartana 40 mg', 'Anlodipino 10 mg', 'Hidroclorotiazida 25 mg']);
  opcoes()[0]!.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
  flushSync();
  expect([campo('Comprimido, mg').value, opcoes()[2]!.getAttribute('aria-checked')]).toEqual(['25', 'true']);
});

it('um princípio só entra preenchido e não pergunta nada', () => {
  abre('Azitromicina 500 mg');
  expect([campo('Comprimido, mg').value, opcoes().length]).toEqual(['500', 0]);
});
