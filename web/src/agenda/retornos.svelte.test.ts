// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le } = vi.hoisted(() => ({ le: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le }));

import { passos } from '../desfazer/passos.svelte';
import type { Fio } from '../nucleo/aovivo';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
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
  Ponta.atual.onopen?.(new Event('open'));
  tela = mount(Retornos, { target: document.body });
  flushSync();
  await passa(0);
  le.mockClear();
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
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
