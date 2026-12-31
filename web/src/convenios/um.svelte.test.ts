// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import * as api from '../nucleo/api';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Um from './Um.svelte';

const ouve = new Map<string, Set<(d: unknown) => void>>();
const avisa = (t: string, d: unknown = {}): void => ouve.get(t)?.forEach((f) => f(d));
const numeros = { consultas: 4, pacientes: 3, faltas: 1, atendimentos: 0, faturado: 0, recebido: 0, em_aberto: 0, negado: 0, ticket_medio: null, dias_ate_pagar: null, dias_do_atendimento: null, fichas: 3 };
let peca: Record<string, unknown> | null = null;
let pedidos: string[] = [];

beforeEach(() => {
  vi.useFakeTimers();
  sessao.eu = { usuario: { id: 'nico', nome: 'Nico Exemplo' }, clinica: { id: 'c', nome: 'Exemplo' }, permissoes: [], modulos: [] } as unknown as Eu;
  vi.spyOn(aoVivo, 'ouve').mockImplementation((t, f) => {
    const s = ouve.get(t) ?? new Set();
    ouve.set(t, s.add(f));
    return () => s.delete(f);
  });
  vi.spyOn(api, 'le').mockImplementation((async (u: string) => {
    pedidos.push(u.split('?')[0]!);
    if (u.includes('/numeros')) return numeros;
    if (u.includes('/extrato')) return { itens: [], cursor: null };
    return { id: 'v1', nome: 'Convênio Exemplo', ativo: true, tambem: [], servicos: [], motivos: [], versao: 1 };
  }) as typeof api.le);
});
afterEach(async () => {
  if (peca) await unmount(peca);
  peca = null;
  sessao.eu = null;
  vi.restoreAllMocks();
  vi.useRealTimers();
});
async function espera(): Promise<string[]> {
  flushSync();
  await vi.advanceTimersByTimeAsync(1000);
  const v = pedidos.sort();
  pedidos = [];
  return v;
}

it('horário que muda relê só os números do convênio; dinheiro que muda relê tudo', async () => {
  peca = mount(Um, { target: document.body, props: { id: 'v1' } });
  expect(await espera()).toEqual(['/convenios/v1', '/convenios/v1/extrato', '/convenios/v1/numeros']);
  avisa('compromisso', { id: 'a' });
  avisa('compromisso', { id: 'b' });
  expect(await espera()).toEqual(['/convenios/v1/numeros']);
  avisa('mudou', { tipo: 'caixa' });
  avisa('compromisso', { id: 'c' });
  expect(await espera()).toEqual(['/convenios/v1', '/convenios/v1/extrato', '/convenios/v1/numeros']);
});
