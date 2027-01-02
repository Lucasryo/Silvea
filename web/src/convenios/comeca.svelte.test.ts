// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';

const { le, pede } = vi.hoisted(() => ({ le: vi.fn(), pede: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le, pede }));

import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Comeca from './Comeca.svelte';
import { daPlanilha, maisPerto } from './comeca';
import { opcoes } from './opcoes.svelte';
import type { Ficha } from './tipos';

let tela: Record<string, unknown> | undefined;
afterEach(() => {
  if (tela) void unmount(tela);
  tela = undefined;
  opcoes.itens = null;
  document.body.innerHTML = '';
  vi.clearAllMocks();
});

it('o nome da planilha marca o convênio só quando é o mesmo', () => {
  expect(daPlanilha(['UNIMED', 'Bradesco saude', 'Unimed Manaus', 'SUS', 'PARTICULAR'])).toEqual(['Unimed', 'Bradesco Saúde']);
  expect(daPlanilha([])).toEqual([]);
});

it('o convênio que a planilha cita já vem marcado, e um toque tira', async () => {
  sessao.eu = { permissoes: ['ConfigurarFaturamento'], modulos: [], clinica: { fuso: 'America/Manaus' }, usuario: {} } as unknown as Eu;
  le.mockImplementation((r: string) => Promise.resolve(r.includes('a-vincular') ? { fichas: 3, itens: [{ texto: 'UNIMED', fichas: 2, sugestao: null }, { texto: 'Unimed Manaus', fichas: 1, sugestao: null }] } : { itens: [] }));
  tela = mount(Comeca, { target: document.body, props: {} }) as Record<string, unknown>;
  const unimed = (): HTMLButtonElement => [...document.querySelectorAll<HTMLButtonElement>('button[aria-pressed]')].find((b) => b.textContent === 'Unimed')!;
  await vi.waitFor(() => { flushSync(); expect(unimed().getAttribute('aria-pressed')).toBe('true'); });
  expect(document.querySelectorAll('button[aria-pressed="true"]').length).toBe(1);
  expect(document.body.textContent).toContain('A sua planilha cita Unimed. Já veio marcado: toque para tirar.');
  unimed().click();
  flushSync();
  expect(unimed().getAttribute('aria-pressed')).toBe('false');
  expect(pede).not.toHaveBeenCalled();
});

it.each(['novo', 'já guardado'])('quem só atende por convênio, %s, não perde o valor: sem serviço com preço, a tela pede o da consulta e guarda os dois', async (qual) => {
  sessao.eu = { permissoes: ['ConfigurarFaturamento'], modulos: [], clinica: { fuso: 'America/Manaus' }, usuario: {} } as unknown as Eu;
  const servico = { procedimento_id: 's1', nome: 'Consulta', tabela: 0, preco: null as number | null, desde: null };
  let servicos: (typeof servico)[] = [];
  const f = (): Ficha => ({ id: 'u', nome: 'Unimed', ativo: true, servicos, enviar_em: null, paga_em: null, versao: 1, tambem: [], retencoes: [] }) as unknown as Ficha;
  le.mockImplementation((r: string) => Promise.resolve(r === '/convenios/u' ? f() : { itens: qual !== 'novo' && r === '/convenios/opcoes' ? [{ id: 'u', nome: 'Unimed' }] : [] }));
  pede.mockImplementation((_: string, r: string) => {
    if (r.startsWith('/procedimentos/')) servicos = [servico];
    if (r.endsWith('/precos')) servicos = [{ ...servico, preco: 12_000 }];
    return Promise.resolve(r.startsWith('/convenios/') && !r.endsWith('/precos') ? { id: 'u', nome: 'Unimed', ativo: true, versao: 1 } : f());
  });
  const foi: string[] = [];
  const t = mount(Comeca, { target: document.body, props: { onpronto: () => foi.push('pronto') } }) as Record<string, unknown> & { salva: () => Promise<boolean> };
  tela = t;
  const campo = (rotulo: string): HTMLInputElement | undefined => [...document.querySelectorAll<HTMLInputElement>('input')].find((x) => x.labels?.[0]?.textContent?.startsWith(rotulo));
  const poe = (x: HTMLInputElement, v: string): void => { x.value = v; x.dispatchEvent(new Event('input', { bubbles: true })); flushSync(); };
  await vi.waitFor(() => { flushSync(); expect(document.body.textContent).toContain('Unimed'); });
  if (qual === 'novo') [...document.querySelectorAll<HTMLButtonElement>('button[aria-pressed]')].find((b) => b.textContent === 'Unimed')!.click();
  await vi.waitFor(() => { flushSync(); expect(campo('Pagam pela consulta')).toBeTruthy(); });
  expect(campo('Quanto a sua consulta')).toBeUndefined();
  poe(campo('Pagam pela consulta')!, '120');
  expect(await t.salva()).toBe(false);
  expect(pede).not.toHaveBeenCalled();
  flushSync();
  expect(document.body.textContent).toContain('Ponha 0 se não atende sem.');
  poe(campo('Quanto a sua consulta')!, '300');
  expect(await t.salva()).toBe(true);
  expect(pede.mock.calls.map((c) => [c[0], (c[1] as string).replace(/procedimentos.*/, 'procedimentos')])).toEqual([['PUT', '/procedimentos'], ...(qual === 'novo' ? [['PUT', expect.stringContaining('/convenios/')]] : []), ['POST', '/convenios/u/precos']]);
  expect(pede.mock.calls[0]![2]).toEqual({ versao: 0, nome: 'Consulta', preco: 30_000 });
  expect(pede.mock.calls.at(-1)![2]).toMatchObject({ itens: [{ procedimento_id: 's1', preco: 12_000 }] });
  expect(foi).toEqual(['pronto']);
});

it('0 em "quanto custa sem convênio" não vira consulta de graça: o atendimento fica sem preço', async () => {
  sessao.eu = { permissoes: ['ConfigurarFaturamento'], modulos: [], clinica: { fuso: 'America/Manaus' }, usuario: {} } as unknown as Eu;
  let servicos: object[] = [];
  const f = (): Ficha => ({ id: 'u', nome: 'Unimed', ativo: true, servicos, enviar_em: null, paga_em: null, versao: 1, tambem: [], retencoes: [] }) as unknown as Ficha;
  le.mockImplementation((r: string) => Promise.resolve(r === '/convenios/u' ? f() : r === '/agenda/catalogo' ? { tipos: [{ nome: 'Retorno' }, { nome: 'Consulta clínica' }] } : r.includes('a-vincular') ? { itens: [{ texto: 'Unimed Curitiba', fichas: 12, sugestao: null }] } : { itens: r === '/convenios/opcoes' ? [{ id: 'u', nome: 'Unimed' }] : [] }));
  pede.mockImplementation((_: string, r: string) => {
    if (r.startsWith('/procedimentos/')) servicos = [{ procedimento_id: 's1', nome: 'Consulta clínica', tabela: 0, preco: null, desde: null }];
    return Promise.resolve(r === '/convenios/vincular' ? { quantas: 12, faltam: 0 } : f());
  });
  const poepreco = vi.fn(() => Promise.resolve(true));
  const t = mount(Comeca, { target: document.body, props: { poepreco } }) as Record<string, unknown> & { salva: () => Promise<boolean> };
  tela = t;
  const campo = (rotulo: string): HTMLInputElement | undefined => [...document.querySelectorAll<HTMLInputElement>('input')].find((x) => x.labels?.[0]?.textContent?.includes(rotulo));
  const poe = (x: HTMLInputElement, v: string): void => { x.value = v; x.dispatchEvent(new Event('input', { bubbles: true })); flushSync(); };
  await vi.waitFor(() => { flushSync(); expect(campo('Pagam pela consulta')).toBeTruthy(); });
  poe(campo('Pagam pela consulta')!, '120');
  poe(campo('Quanto a sua consulta')!, '0');
  expect(campo('12 fichas dizem “Unimed Curitiba”. É o mesmo que Unimed')!.checked).toBe(false);
  campo('Unimed Curitiba')!.click();
  flushSync();
  expect(await t.salva()).toBe(true);
  expect(poepreco).not.toHaveBeenCalled();
  expect(pede.mock.calls[0]![2]).toEqual({ versao: 0, nome: 'Consulta clínica', preco: 0 });
  expect(pede.mock.calls.at(-1)!.slice(1)).toEqual(['/convenios/vincular', { texto: 'Unimed Curitiba', convenio_id: 'u' }]);
});

it('o nome parecido só se oferece quando um só serve', () => {
  expect([maisPerto('UNIMED CURITIBA', ['Unimed', 'Amil']), maisPerto('Unimed', ['Unimed']), maisPerto('Unimedica', ['Unimed']), maisPerto('Unimed Rio Mar', ['Unimed', 'Unimed Rio'])]).toEqual(['Unimed', null, null, null]);
});
