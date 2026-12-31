// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { pede } = vi.hoisted(() => ({ pede: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), pede }));

import type { Clinica } from '../nucleo/tipos';
import type { VideoDoLink } from '../video/tipos';
import type { Vez as TipoVez } from './tipos';
import Vez from './Vez.svelte';

/** O celular de quem espera: quantas vezes ele pergunta pelo vídeo a cada volta, e o que ainda chega sozinho. */
const AGORA = new Date('2026-12-21T13:20:00Z');
const base = { area: 'medica', jeito: 'equipe', por_video: true, tutor: null, situacao: 'chegou', inicio: '2026-12-21T13:30:00Z', profissional: 'Dra. Marina Falcão', tipo: 'Consulta', duracao_min: 30, preparo: null, chegou_em: '2026-12-21T13:10:00Z', posicao: 3 } as unknown as TipoVez;
const fechado = { ligado: true, janela: 'cedo', abre_em: null, sala: null } as unknown as VideoDoLink;
const aberto = { ...fechado, janela: 'aberta' } as VideoDoLink;
let vez: TipoVez;
let video: VideoDoLink;
let tela: Record<string, unknown> | undefined;
const idas = (c: string): number => pede.mock.calls.filter((x) => x[1] === c).length;
const texto = (): string => document.body.textContent.replace(/\s+/g, ' ');
const passa = async (ms: number): Promise<void> => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
async function abre(v: Partial<TipoVez>): Promise<void> {
  vez = { ...base, ...v };
  tela = mount(Vez, { target: document.body, props: { clinica: { nome: 'Lumiar', fuso: 'America/Sao_Paulo' } as Clinica, paciente: 'Nair', inicial: vez } });
  flushSync();
  await passa(0);
}
beforeEach(() => {
  vi.useFakeTimers({ now: AGORA });
  // No meio do sorteio: cada volta leva 30 segundos.
  vi.spyOn(Math, 'random').mockReturnValue(0.5);
  video = fechado;
  pede.mockReset().mockImplementation(async (_: string, c: string) => (c === '/p/video' ? video : { ...vez }));
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
  vi.restoreAllMocks();
  vi.useRealTimers();
});

it('por vídeo, pergunta uma vez ao abrir e uma por volta', async () => {
  await abre({});
  expect([idas('/p/chegada'), idas('/p/video')]).toEqual([1, 1]);
  await passa(300_000);
  expect([idas('/p/chegada'), idas('/p/video')]).toEqual([11, 11]);
});
it('a sala que abre no meio da espera aparece na volta seguinte', async () => {
  await abre({});
  expect(texto()).not.toContain('Entrar na sala de vídeo');
  video = aberto;
  await passa(30_000);
  expect(texto()).toContain('Entrar na sala de vídeo');
});
it('na clínica, o vídeo aberto por quem atende aparece, no começo ou no meio do atendimento', async () => {
  await abre({ por_video: false });
  await passa(60_000);
  expect(idas('/p/video')).toBe(0);
  vez = { ...vez, situacao: 'atendimento' } as TipoVez;
  await passa(30_000);
  expect(idas('/p/video')).toBe(1);
  expect(texto()).not.toContain('Entrar no vídeo');
  video = aberto;
  await passa(30_000);
  expect(texto()).toContain('Entrar no vídeo');
});
it('mudou de passo, confere o vídeo na mesma hora', async () => {
  await abre({});
  vez = { ...vez, situacao: 'atendimento' } as TipoVez;
  pede.mockImplementation(async (_: string, c: string) => {
    if (c === '/p/video') return video;
    video = aberto;
    return { ...vez };
  });
  await passa(30_000);
  expect(texto()).toContain('Entrar no vídeo');
});
