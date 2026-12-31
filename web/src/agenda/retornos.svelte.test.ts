// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le, pede } = vi.hoisted(() => ({ le: vi.fn(), pede: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le, pede }));

import { passos } from '../desfazer/passos.svelte';
import { ErroApi } from '../nucleo/api';
import type { Fio } from '../nucleo/aovivo';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Compromisso, Eu } from '../nucleo/tipos';
import { agenda } from './estado.svelte';
import type { Retorno } from './retorno';
import Retornos from './Retornos.svelte';

/** Quantas vezes a lista de retornos vai ao servidor, e se o que mudou continua chegando. */
class Ponta implements Fio {
  static atual: Ponta;
  onopen: Fio['onopen'] = null;
  onerror: Fio['onerror'] = null;
  #ouve = new Map<string, (e: MessageEvent<string>) => void>();
  constructor() {
    Ponta.atual = this;
  }
  addEventListener(t: string, f: (e: MessageEvent<string>) => void): void {
    this.#ouve.set(t, f);
  }
  close(): void {}
  chega(t: string, dado: object = {}): void {
    this.#ouve.get(t)?.(new MessageEvent(t, { data: JSON.stringify(dado) }));
  }
}
const r = (nome: string): Retorno => ({ id: nome, paciente: { id: nome, nome }, profissional_id: 'd1', tipo_id: 't1', atendido_em: '2026-11-01T13:00:00Z', retorno_em: '2026-12-20', atrasado_dias: 1, versao: 1 });
const horario = { id: 'c1', versao: 2, situacao: 'marcado' };
let servidor: Retorno[];
let tela: Record<string, unknown> | undefined;
let soltaAgenda: () => void;
const passa = async (ms: number): Promise<void> => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
const texto = (): string => document.body.textContent;
/** A resposta de uma gravação feita neste aparelho. */
const gravou = (): void => {
  passos.vez++;
  flushSync();
};

beforeEach(async () => {
  vi.useFakeTimers();
  vi.stubGlobal('EventSource', Ponta);
  servidor = [r('Nair Coelho')];
  le.mockReset().mockImplementation(async () => ({ itens: servidor }));
  sessao.eu = { permissoes: [], modulos: ['retorno_no_prazo'], clinica: { fuso: 'America/Sao_Paulo' } } as unknown as Eu;
  aoVivo.liga();
  // A moldura ouve antes da tela, e a agenda guarda onde cada horário estava.
  agenda.comps.clear();
  soltaAgenda = aoVivo.ouve('compromisso', (d) => agenda.aplica(d as Compromisso, true));
  Ponta.atual.onopen?.(new Event('open'));
  tela = mount(Retornos, { target: document.body });
  flushSync();
  await passa(0);
  le.mockClear();
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  soltaAgenda();
  aoVivo.desliga();
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it.each([['a resposta', 'o aviso'], ['o aviso', 'a resposta']])('gravou aqui, e %s chega antes: uma busca só, em menos de meio segundo', async (primeiro) => {
  servidor = [];
  const aviso = (): void => Ponta.atual.chega('compromisso', horario);
  const [a, b] = primeiro === 'a resposta' ? [gravou, aviso] : [aviso, gravou];
  a();
  await passa(80);
  b();
  await passa(400);
  expect(texto()).not.toContain('Nair Coelho');
  await passa(5_000);
  expect(le).toHaveBeenCalledTimes(1);
});
it('o aviso que chega depois da busca ainda busca de novo', async () => {
  gravou();
  await passa(350);
  expect(le).toHaveBeenCalledTimes(1);
  servidor = [r('Raul Pimenta')];
  Ponta.atual.chega('compromisso', horario);
  await passa(1_300);
  expect(le).toHaveBeenCalledTimes(2);
  expect(texto()).toContain('Raul Pimenta');
});
it('mudança em outro aparelho entra sozinha, mesmo de quem não estava na lista', async () => {
  servidor = [r('Nair Coelho'), r('Raul Pimenta')];
  Ponta.atual.chega('compromisso', horario);
  await passa(1_300);
  expect(texto()).toContain('Raul Pimenta');
  expect(le).toHaveBeenCalledTimes(1);
});
it('sem o fio ligado, o que foi feito aqui também busca', async () => {
  aoVivo.desliga();
  servidor = [];
  gravou();
  await passa(400);
  expect(texto()).not.toContain('Nair Coelho');
});

const h = (mais: Partial<Compromisso> = {}): Compromisso =>
  ({ id: 'h1', paciente: { id: 'Elza Prado', nome: 'Elza Prado' }, profissional_id: 'd1', sala_id: null, tipo_id: 't1', inicio: '2026-12-22T13:00:00Z', fim: '2026-12-22T13:30:00Z', situacao: 'marcado', encaixe: false, nota: null, chegou_em: null, comecou_em: null, terminou_em: null, versao: 1, ...mais });
/** Quantas vezes a lista se relê por causa deste aviso. */
const rele = async (c: Compromisso): Promise<number> => {
  le.mockClear();
  Ponta.atual.chega('compromisso', c);
  await passa(1_300);
  return le.mock.calls.length;
};
it('marcar, confirmar, trocar de serviço, chegar e atender não releem a lista', async () => {
  let c = h();
  expect(await rele(c)).toBe(0);
  for (const mais of [{ situacao: 'confirmado' }, { tipo_id: 't2' }, { sala_id: 's1' }, { situacao: 'chegou' }, { situacao: 'atendimento' }] as Partial<Compromisso>[]) {
    c = { ...c, ...mais, versao: c.versao + 1 };
    expect([mais, await rele(c)]).toEqual([mais, 0]);
  }
});
it.each<[string, Partial<Compromisso>]>([
  ['terminou', { situacao: 'finalizado' }],
  ['desmarcou', { situacao: 'cancelado' }],
  ['faltou', { situacao: 'faltou' }],
  ['foi para outro profissional', { profissional_id: 'd2' }],
  ['mudou de hora', { inicio: '2026-10-01T13:00:00Z' }],
  ['passou para outra pessoa', { paciente: { id: 'Caio Reis', nome: 'Caio Reis' } }],
  ['pulou um aviso, e o lugar guardado é velho', { versao: 3 }],
])('um horário de quem não está na lista %s: relê, porque alguém pode entrar', async (_, mais) => {
  await rele(h());
  servidor = [r('Nair Coelho'), r('Elza Prado')];
  expect(await rele(h({ versao: 2, ...mais }))).toBe(1);
  expect(texto()).toContain('Elza Prado');
});
it.each([
  ['a resposta se perdeu, e a repetição é recusada por versão antiga', 'versao_antiga'],
  ['outra pessoa levou o mesmo horário ao mesmo lugar antes', 'horario_ocupado'],
])('mudou de profissional aqui, e %s: o aviso relê', async (_, codigo) => {
  await rele(h());
  let recusa = (): void => {};
  pede.mockImplementationOnce(() => new Promise((__, nao) => (recusa = () => nao(new ErroApi(409, codigo, 'Alguém mudou antes.')))));
  const indo = agenda.move('h1', { inicio: h().inicio, profissional_id: 'd2', sala_id: null });
  await passa(0);
  expect(agenda.comps.get('h1')?.profissional_id).toBe('d2');
  servidor = [r('Nair Coelho'), r('Elza Prado')];
  expect(await rele(h({ versao: 2, profissional_id: 'd2' }))).toBe(1);
  expect(texto()).toContain('Elza Prado');
  le.mockImplementation(async (url: string) => (url.includes('/compromissos/') ? h({ versao: 2, profissional_id: 'd2' }) : { itens: servidor }));
  recusa();
  await indo;
});
it('horário que esta tela não conhecia: relê', async () => {
  expect(await rele(h({ versao: 2, situacao: 'confirmado' }))).toBe(1);
});
it('quem está na lista marcou, com o mesmo profissional: sai', async () => {
  const nair = { id: 'Nair Coelho', nome: 'Nair Coelho' };
  expect(await rele(h({ id: 'h2', paciente: nair, profissional_id: 'd2' }))).toBe(0);
  servidor = [];
  expect(await rele(h({ paciente: nair }))).toBe(1);
  expect(texto()).not.toContain('Nair Coelho');
});
it('na tela de quem atende, o que é do colega não relê, a não ser que tenha saído da agenda dela', async () => {
  await unmount(tela!);
  tela = mount(Retornos, { target: document.body, props: { so: 'd1' } });
  await passa(0);
  await rele(h({ id: 'h2', profissional_id: 'd2' }));
  expect(await rele(h({ id: 'h2', profissional_id: 'd2', situacao: 'finalizado', versao: 2 }))).toBe(0);
  await rele(h());
  expect(await rele(h({ profissional_id: 'd2', versao: 2 }))).toBe(1);
  await rele(h({ id: 'h3' }));
  expect(await rele(h({ id: 'h3', situacao: 'finalizado', versao: 2 }))).toBe(1);
});
it('aviso no meio de uma leitura, ou depois de uma que falhou, sempre relê, e a resposta velha não passa por cima', async () => {
  let solta = (): void => {};
  le.mockImplementationOnce(() => new Promise((ok) => (solta = () => ok({ itens: [r('Quem saiu')] }))));
  Ponta.atual.chega('recarregue');
  servidor = [r('Raul Pimenta')];
  expect(await rele(h())).toBe(1);
  solta();
  await passa(0);
  expect(texto()).toContain('Raul Pimenta');
  le.mockRejectedValueOnce(new Error('caiu'));
  Ponta.atual.chega('recarregue');
  await passa(0);
  expect(await rele(h({ id: 'h2' }))).toBe(1);
});
it('o que muda sem aviso chega na leitura de garantia, uma só', async () => {
  for (let i = 0; i < 10; i++) expect(await rele(h({ id: `n${i}` }))).toBe(0);
  servidor = [];
  le.mockClear();
  await passa(17 * 60_000);
  expect(texto()).not.toContain('Nair Coelho');
  await passa(60 * 60_000);
  expect(le).toHaveBeenCalledTimes(1);
});
