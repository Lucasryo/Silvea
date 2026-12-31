// @vitest-environment happy-dom
import { flushSync } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { agenda } from '../agenda/estado.svelte';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import { segunda, somaDias } from '../nucleo/tempo';
import type { Compromisso, Dia, Eu } from '../nucleo/tipos';
import { abre, contada, legenda } from './legenda.svelte';
import { segue } from './legenda-busca.svelte';

/** A sessão de cada horário, com o número que o servidor tem agora. Um aviso muda o número, e a tela nunca mostra o velho. */
let pediu: Dia[], n: number, segura: ((semana: Dia) => Promise<void> | undefined), fora: Set<string>, ouve: Map<string, (e: { data: string }) => void>, para: () => void, versao = 1;
const sem = (i: number): Dia => somaDias(segunda(sessao.hoje), i * 7);
const h = (i: number, id = `s${i}`): Compromisso => ({ id, paciente: { id: `p${id}`, nome: 'Ana' }, profissional_id: 'c', sala_id: null, tipo_id: 't', inicio: `${sem(i)}T13:00:00Z`, fim: `${sem(i)}T13:30:00Z`, situacao: 'marcado', encaixe: false, nota: null, versao: ++versao }) as Compromisso;
const passa = async (ms = 300): Promise<void> => {
  flushSync();
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
const avisa = (tipo = 'compromisso', d: unknown = h(0)): void => ouve.get(tipo)!({ data: JSON.stringify(d) });
/** Carrega as semanas como quem anda para a frente na agenda, e para na última. */
async function anda(quantas: number): Promise<void> {
  for (let i = 0; i < quantas; i++) {
    void agenda.mostra(sem(i));
    await passa();
  }
  pediu = [];
}
beforeEach(() => {
  vi.useFakeTimers({ now: Date.parse('2026-12-21T13:20:00Z') });
  [pediu, n, segura, fora, ouve] = [[], 1, () => undefined, new Set(), new Map()];
  vi.stubGlobal('EventSource', class {
    onopen = null;
    addEventListener(t: string, f: (e: { data: string }) => void): void { ouve.set(t, f); }
    close(): void { /* nada */ }
  });
  vi.stubGlobal('fetch', async (u: string) => {
    const q = new URL(u, 'http://x').searchParams, de = q.get('de')!;
    const i = Math.round((Date.parse(de) - Date.parse(sem(0))) / (7 * 86_400_000));
    if (!u.includes('na-agenda')) return new Response(JSON.stringify({ agora: new Date().toISOString(), profissionais: [], salas: [], tipos: [], bloqueios: [], compromissos: u.includes('/agenda?') ? [h(i)] : [], itens: [] }), { status: 200 });
    pediu.push(de);
    const itens = [`s${i}`].filter((id) => !fora.has(id)).map((id) => ({ compromisso_id: id, nome: null, n, total: 10 }));
    await segura(de);
    return new Response(JSON.stringify({ itens }), { status: 200 });
  });
  sessao.agora = Date.now();
  sessao.eu = { usuario: { id: 'b', profissional_id: null }, permissoes: ['VerAgenda'], modulos: ['sessoes_fisio'], areas: ['reabilitacao'], area: 'reabilitacao', clinica: { fuso: 'America/Sao_Paulo' } } as unknown as Eu;
  aoVivo.liga();
  agenda.comps.clear();
  agenda.liga();
  void agenda.recarrega();
  legenda.sessao.clear();
  para = segue();
});
afterEach(async () => {
  para();
  // A memória da agenda é uma só: a próxima volta começa só com a semana de hoje.
  void agenda.mostra(sessao.hoje);
  void agenda.recarrega();
  await passa();
  agenda.desliga();
  aoVivo.desliga();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it.each([[1, 1], [5, 2], [13, 2]])('com %i semanas na memória, um aviso conta de novo só a que está à vista e a de hoje: %i', async (quantas, vezes) => {
  await anda(quantas);
  avisa();
  await passa();
  expect(pediu).toEqual([...new Set([sem(quantas - 1), sem(0)])]);
  expect(pediu).toHaveLength(vezes);
});
it('a semana que se abre depois do aviso não mostra o número velho nem por um instante', async () => {
  await anda(5);
  expect([contada('s4'), contada('s2'), contada('s0')]).toEqual(['1 de 10', '1 de 10', '1 de 10']);
  n = 2;
  avisa();
  expect(contada('s2')).toBe('');
  await passa();
  expect([contada('s4'), contada('s0')]).toEqual(['2 de 10', '2 de 10']);
  void agenda.mostra(sem(2));
  flushSync();
  expect(contada('s2')).toBe('');
  await passa();
  expect(contada('s2')).toBe('2 de 10');
  // Voltou para uma semana que já está certa: não pergunta de novo.
  pediu = [];
  void agenda.mostra(sem(4));
  await passa();
  expect(pediu).toEqual([]);
});
it('sessão anotada na ficha também', async () => {
  await anda(3);
  n = 3;
  avisa('mudou', { tipo: 'sessao' });
  expect(contada('s1')).toBe('');
  await passa();
  expect([pediu, contada('s2')]).toEqual([[sem(2), sem(0)], '3 de 10']);
});
it('a resposta pedida antes do aviso, que chega depois, não vale na semana que ficou para trás', async () => {
  let solta = (): void => {};
  segura = (s) => (s === sem(1) ? new Promise((ok) => (solta = ok)) : undefined);
  await anda(2);
  void agenda.mostra(sem(2));
  n = 2;
  avisa();
  solta();
  await passa();
  expect(contada('s1')).toBe('');
});
it('a resposta velha que chega depois da nova não apaga a nova', async () => {
  const soltas: (() => void)[] = [];
  segura = () => new Promise((ok) => soltas.push(ok));
  await passa();
  n = 2;
  avisa();
  await passa();
  soltas[1]!();
  await passa();
  expect(contada('s0')).toBe('2 de 10');
  soltas[0]!();
  await passa();
  expect(contada('s0')).toBe('2 de 10');
});
it('o horário que saiu do tratamento perde a legenda', async () => {
  await anda(1);
  fora.add('s0');
  avisa();
  await passa();
  expect(contada('s0')).toBe('');
});
it('um horário aberto de outra semana se conta enquanto está na tela', async () => {
  await anda(4);
  avisa();
  await passa();
  pediu = [];
  const fecha = abre('s2')!;
  await passa();
  expect([pediu, contada('s2')]).toEqual([[sem(2)], '1 de 10']);
  n = 2;
  avisa();
  await passa();
  expect(contada('s2')).toBe('2 de 10');
  fecha();
  pediu = [];
  avisa();
  await passa();
  expect(pediu).toEqual([sem(3), sem(0)]);
});
it('sem internet na hora do aviso, a semana à vista se conta na próxima mudança', async () => {
  await anda(2);
  const certo = fetch;
  vi.stubGlobal('fetch', async (u: string) => (String(u).includes('na-agenda') ? new Response('{"erro":{"codigo":"interno"}}', { status: 400 }) : certo(u)));
  n = 2;
  avisa();
  await passa();
  vi.stubGlobal('fetch', certo);
  avisa();
  await passa();
  expect(contada('s1')).toBe('2 de 10');
});
