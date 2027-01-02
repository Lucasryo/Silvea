// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le } = vi.hoisted(() => ({ le: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le }));

import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import type { Mudanca, Parte } from './mudanca';
import Tela from './Mudanca.svelte';

/** O que a tela pede enquanto a mudança anda sozinha no servidor. */
const parte = (id: string, nome: string, situacao: string): Parte => ({ id, tipo: id, nome, arquivo: `${id}.csv`, folha: '', situacao, total: 100, andou: 0, certeza: 90, colunas: [], faltam: [], contas: { nova: 100 }, sistema: null, escondida: false });
let la: Mudanca;
let tela: Record<string, unknown> | undefined;
const passa = async (ms: number): Promise<void> => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
const pedidos = (): string[] => le.mock.calls.map((c) => ((c[0] as string).includes('andamento') ? 'pouco' : 'tudo'));
const trilho = (n: number): string => document.querySelectorAll<HTMLElement>('.trilho i')[n]!.style.transform;

beforeEach(async () => {
  vi.useFakeTimers();
  vi.stubGlobal('scrollTo', () => {});
  sessao.eu = { usuario: { id: 'u' }, clinica: { nome: 'Lumiar', fuso: 'America/Sao_Paulo' }, modulos: [], permissoes: [] } as unknown as Eu;
  la = { id: 'm', fonte: 'X', situacao: 'entrando', criada_por: 'S', criada_em: '', pronta_em: null, desfeita_em: null, versao: 4, contas_arquivos: { total: 1, chegando: 0, lidos: 1, recusados: 0, tamanho: 1 }, arquivos: [], partes: [parte('pacientes', 'Pacientes', 'entrando'), parte('agenda', 'Agenda', 'conferida')], sem_dono: { profissional: [], tipo: [] }, equipe: [], tipos_atendimento: [], tipos: [], vista: { pacientes: [{ nome: 'Nair Coelho', entrou: false }], horarios: [] }, parecidas: { quantas: 0, itens: [] } };
  le.mockReset();
  le.mockImplementation(async (u: string) => {
    const { id, situacao, versao, partes } = la;
    return structuredClone(u.includes('andamento') ? { id, situacao, versao, partes: partes.map((p) => ({ id: p.id, situacao: p.situacao, total: p.total, andou: p.andou })) } : la);
  });
  tela = mount(Tela, { target: document.body, props: { id: 'm' } });
  await passa(0);
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('enquanto anda, busca tudo só de cinco em cinco segundos, e a barra segue de segundo em segundo', async () => {
  for (let s = 1; s <= 60; s++) {
    la.partes[0]!.andou = s;
    await passa(1000);
    expect(trilho(0)).toBe(`scaleX(${s / 100})`);
  }
  expect([pedidos().filter((p) => p === 'tudo').length, pedidos().filter((p) => p === 'pouco').length]).toEqual([13, 48]);
});

it('mudou algo além da conta, busca tudo na hora', async () => {
  await passa(1000);
  la.partes[0]!.situacao = 'pronta';
  la.partes[1]!.situacao = 'entrando';
  la.vista.pacientes[0]!.entrou = true;
  await passa(1000);
  expect(pedidos()).toEqual(['tudo', 'pouco', 'pouco', 'tudo']);
  expect(document.querySelector('.entrou')!.textContent).toBe('Nair Coelho');
  la = { ...la, situacao: 'provando', versao: 5 };
  await passa(1000);
  expect(document.body.textContent).toContain('Abrindo tudo de novo para conferir');
  expect(pedidos().slice(4)).toEqual(['pouco', 'tudo']);
});

it('nome que entra aparece em até cinco segundos, e queda no meio volta buscando tudo', async () => {
  la.vista.pacientes[0]!.entrou = true;
  await passa(4000);
  expect(document.querySelector('.entrou')).toBeNull();
  await passa(1000);
  expect(document.querySelector('.entrou')).not.toBeNull();
  le.mockRejectedValueOnce(new TypeError('sem rede'));
  await passa(1000);
  expect(document.querySelector('[role=alert]')).not.toBeNull();
  await passa(3000);
  expect(document.querySelector('[role=alert]')).toBeNull();
  expect(pedidos().at(-1)).toBe('tudo');
});
