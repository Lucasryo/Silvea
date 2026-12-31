// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const { le } = vi.hoisted(() => ({ le: vi.fn() }));
vi.mock('../nucleo/api', async (o) => ({ ...(await o<object>()), le }));

import type { Fio } from '../nucleo/aovivo';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import NaConsulta from './NaConsulta.svelte';
import type { VideoDaConsulta } from './tipos';

/** Consulta aberta numa clínica com o vídeo ligado: quantas vezes ela pergunta pelo vídeo, e o que ainda chega sozinho. */
const naClinica = { cabe: true, minha: true, por_video: false, janela: 'aberta', abre_em: null, sala: null, conversas: [], falta_presencial: false, area: 'medica' } as unknown as VideoDaConsulta;
const sala = { id: 's1', paciente_aqui: true, equipe_aqui: false, comecou_em: null, encerrado_em: null, versao: 1 } as unknown as VideoDaConsulta['sala'];
const MINUTO = 60_000;

/** O fio de verdade, com a ponta do servidor na mão do teste. */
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
let servidor: VideoDaConsulta;
let tem = false;
let props = $state({ atendimento: 'a1', compromisso: 'c1', paciente: 'p1', nome: 'Nair Coelho', aberta: true, quer: false, onmarca: () => {}, ontem: (q: boolean) => void (tem = q) });
let tela: Record<string, unknown> | undefined;
const passa = async (ms: number): Promise<void> => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
const texto = (): string => document.body.textContent.replace(/\s+/g, ' ');
async function abre(v: VideoDaConsulta): Promise<void> {
  servidor = v;
  tela = mount(NaConsulta, { target: document.body, props });
  flushSync();
  await passa(0);
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('EventSource', Ponta);
  le.mockReset().mockImplementation(async () => servidor);
  sessao.eu = { permissoes: [], modulos: ['telemedicina'], clinica: { fuso: 'America/Sao_Paulo' } } as unknown as Eu;
  props.quer = false;
  tem = false;
  aoVivo.liga();
  Ponta.atual.onopen?.(new Event('open'));
});
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  aoVivo.desliga();
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it('na clínica, vinte minutos de consulta perguntam uma vez só', async () => {
  await abre(naClinica);
  await passa(20 * MINUTO);
  expect([le.mock.calls.length, tem]).toEqual([1, false]);
});
it('por vídeo, continua perguntando: quem sai da sala não avisa', async () => {
  await abre({ ...naClinica, por_video: true });
  await passa(20 * MINUTO);
  expect([le.mock.calls.length, tem]).toEqual([61, true]);
});
it('a recepção passou o horário para vídeo: a consulta aberta fica sabendo na hora', async () => {
  await abre(naClinica);
  servidor = { ...naClinica, por_video: true };
  Ponta.atual.chega('compromisso', { id: 'outro', versao: 2 });
  await passa(0);
  expect([le.mock.calls.length, tem]).toEqual([1, false]);
  Ponta.atual.chega('compromisso', { id: 'c1', versao: 2 });
  await passa(0);
  expect([tem, texto().includes('Nair ainda não entrou.')]).toEqual([true, true]);
  await passa(MINUTO);
  expect(le.mock.calls.length).toBe(5);
});
it('a sala abriu em outro aparelho: aparece aqui, e passa a olhar quem está nela até fechar', async () => {
  await abre(naClinica);
  servidor = { ...naClinica, sala };
  Ponta.atual.chega('mudou', { tipo: 'video', id: 's1', versao: 1 });
  await passa(0);
  expect([tem, texto().includes('Nair já está na sala.')]).toEqual([true, true]);
  // A internet do paciente caiu: ninguém avisa, é a volta do relógio que mostra.
  servidor = { ...naClinica, sala: { ...sala!, paciente_aqui: false } };
  await passa(20_000);
  expect(texto()).toContain('Nair ainda não entrou.');
  servidor = naClinica;
  Ponta.atual.chega('mudou', { tipo: 'video', id: 's1', versao: 2 });
  await passa(0);
  const n = le.mock.calls.length;
  await passa(10 * MINUTO);
  expect([le.mock.calls.length, tem]).toEqual([n, false]);
});
it('o fio caiu: volta a perguntar de tempos em tempos, e pergunta ao voltar', async () => {
  await abre(naClinica);
  Ponta.atual.onerror?.(new Event('error'));
  servidor = { ...naClinica, sala };
  await passa(20_000);
  expect(tem).toBe(true);
  servidor = naClinica;
  Ponta.atual.onopen?.(new Event('open'));
  await passa(0);
  expect(tem).toBe(false);
});
it('pediram o vídeo num horário da clínica: pergunta na hora e segue olhando', async () => {
  await abre(naClinica);
  servidor = { ...naClinica, janela: 'passou' };
  props.quer = true;
  flushSync();
  await passa(0);
  expect([le.mock.calls.length, texto().includes('Este horário já passou.')]).toEqual([2, true]);
  await passa(MINUTO);
  expect(le.mock.calls.length).toBe(5);
});
it('a leitura que falhou se tenta de novo sozinha', async () => {
  le.mockRejectedValueOnce(new Error('rede'));
  await abre(naClinica);
  servidor = { ...naClinica, por_video: true };
  await passa(20_000);
  expect(tem).toBe(true);
});
it('a resposta velha que chega por último não apaga a nova', async () => {
  let solta = (_: VideoDaConsulta): void => {};
  le.mockImplementationOnce(() => new Promise<VideoDaConsulta>((ok) => (solta = ok)));
  await abre({ ...naClinica, sala });
  Ponta.atual.chega('mudou', { tipo: 'video', id: 's1', versao: 1 });
  await passa(0);
  solta(naClinica);
  await passa(0);
  expect([le.mock.calls.length, tem]).toEqual([2, true]);
});
