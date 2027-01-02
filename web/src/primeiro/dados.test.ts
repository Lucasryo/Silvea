// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { pal } from '../areas/palavras.svelte';
import type { FichaBase } from '../cadastro/campos';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Dados from './Dados.svelte';

/** O passo do papel, da clínica com equipe e sem empresa. */
const ficha = (m: Partial<FichaBase> = {}): FichaBase => ({ versao: 1, nome: 'Clínica Boa Vista', rua: 'Rua das Acácias', numero: '120', bairro: 'Centro', cidade: 'Recife', uf: 'PE', cep: '50000000', cnpj: null, cpf: null, telefone: null, responsavel_nome: 'Otávio Lins', responsavel_registro: 'CRM 21345 PE', faltam: { documento: ['cnpj'] }, ...m }) as FichaBase;
let janela: Record<string, unknown> | undefined;
let gravou: Record<string, unknown>[];
const abre = (f: FichaBase): void => {
  janela = mount(Dados, { target: document.body, props: { f, falta: false, vivo: { nome: '', lugar: '' }, onguardou: () => {} } });
  flushSync();
};
const campo = (): HTMLInputElement => [...document.querySelectorAll('label')].find((l) => l.textContent.includes('CPF'))!.querySelector('input')!;
async function guarda(x: string): Promise<Record<string, unknown>> {
  const c = campo();
  c.value = x;
  c.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
  document.querySelector('form')!.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }));
  await vi.waitUntil(() => gravou.length, { timeout: 5_000 });
  return gravou[0]!;
}
beforeEach(() => {
  pal.sozinho = false;
  gravou = [];
  sessao.eu = { permissoes: [], modulos: [], usuario: { id: 'u' }, clinica: { id: 'c', nome: 'Clínica' } } as unknown as Eu;
  vi.stubGlobal('fetch', async (_c: string, o?: RequestInit) => {
    if (o?.body) gravou.push(JSON.parse(String(o.body)) as Record<string, unknown>);
    return new Response(JSON.stringify(ficha()), { headers: { 'content-type': 'application/json' } });
  });
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('a clínica com equipe e sem CNPJ põe o CPF de quem recebe, e ele vai para o campo dele', async () => {
  abre(ficha());
  const v = await guarda('52998224725');
  expect([v.cpf, v.cnpj ?? null]).toEqual(['52998224725', null]);
  expect(campo().value).toBe('529.982.247-25');
  expect(document.body.textContent).toContain('O CPF sai só em recibo');
});
it('o CPF que já estava guardado aparece, e o CNPJ continua entrando', async () => {
  abre(ficha({ cpf: '52998224725', faltam: { documento: [] } }));
  expect(campo().value).toBe('529.982.247-25');
  const v = await guarda('11222333000181');
  expect([v.cnpj, v.cpf]).toEqual(['11222333000181', null]);
});
it('de quem tem os dois, trocar o CNPJ não apaga o CPF', async () => {
  abre(ficha({ cnpj: '11222333000181', cpf: '52998224725', faltam: { documento: [] } }));
  expect(campo().value).toBe('11.222.333/0001-81');
  const v = await guarda('11444777000161');
  expect(v.cnpj).toBe('11444777000161');
  expect(v).not.toHaveProperty('cpf');
});
