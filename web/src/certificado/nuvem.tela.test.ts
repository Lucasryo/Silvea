// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { beforeEach, expect, it, vi } from 'vitest';
import type { Nuvem as Dado } from './nuvem';

const { foi, agora } = vi.hoisted(() => ({ foi: [] as unknown[][], agora: { v: {} as unknown, vai: 'https://prestador.exemplo/v0/oauth/authorize?x=1' } }));
vi.mock('../nucleo/avisos.svelte', () => ({ avisos: { mostra: (t: string) => foi.push(['disse', t]) } }));
vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { fuso: 'America/Sao_Paulo' } }));
vi.mock('../areas/palavras.svelte', () => ({ pal: { receita: true } }));
vi.mock('../nucleo/api', () => ({
  le: async () => agora.v,
  pede: async (metodo: string, rota: string, corpo: unknown) => {
    foi.push([metodo, rota, corpo]);
    return metodo === 'POST' && rota === '/eu/nuvem' ? { vai: agora.vai } : agora.v;
  },
  recado: (e: Error) => e.message,
}));
import { comeca, dizHoras, mostra, podeIr } from './nuvem';
import Nuvem from './Nuvem.svelte';

const um = (m: Partial<Dado> = {}): Dado => ({ prestadores: [{ id: 'vidaas', nome: 'VIDaaS', como: 'Abra o VIDaaS.' }, { id: 'birdid', nome: 'BirdID', como: 'Abra o BirdID.' }], horas: [1, 4, 12], estado: 'nenhuma', prestador: null, nome: null, vale_ate: null, certificado: null, ...m });
const MEU = { id: 'c', titular: 'MARINA FALCÃO', documento: '***.444.777-**', emissor: 'AC', vale_ate: '2027-12-01T00:00:00Z', prestador: 'birdid', nome: 'BirdID' };
const assenta = async (): Promise<void> => {
  for (let n = 0; n < 8; n += 1) await Promise.resolve();
  flushSync();
};
const botao = (t: string): HTMLButtonElement | undefined => [...document.querySelectorAll('button')].find((b) => b.textContent?.trim() === t);
const aba = { opener: {} as unknown, location: { replace: vi.fn() }, close: vi.fn() };
beforeEach(() => {
  foi.length = 0;
  agora.vai = 'https://prestador.exemplo/v0/oauth/authorize?x=1';
  aba.location.replace.mockClear();
  aba.close.mockClear();
  vi.stubGlobal('open', () => aba);
  vi.stubGlobal('matchMedia', () => ({ matches: false }));
});

it('em dois toques vai ao celular, com um turno escolhido, e segue quando volta', async () => {
  agora.v = um();
  const pronto = vi.fn();
  const t = mount(Nuvem, { target: document.body, props: { onpronto: pronto } });
  await assenta();
  expect(botao('Autorizar no celular')!.disabled).toBe(true);
  botao('BirdID')!.click();
  await assenta();
  agora.v = um({ estado: 'pedida', prestador: 'birdid', nome: 'BirdID' });
  botao('Autorizar no celular')!.click();
  await assenta();
  expect(foi[0]).toEqual(['POST', '/eu/nuvem', { prestador: 'birdid', horas: 4 }]);
  expect(aba.location.replace).toHaveBeenCalledWith(agora.vai);
  expect(aba.opener).toBeNull();
  expect(document.body.textContent).toContain('Esperando o seu sim');
  agora.v = um({ estado: 'viva', prestador: 'birdid', nome: 'BirdID', vale_ate: '2026-12-21T17:30:00Z', certificado: MEU });
  document.dispatchEvent(new Event('visibilitychange'));
  await assenta();
  expect(document.body.textContent).toContain('Até 14:30, o PIN basta');
  expect(pronto).toHaveBeenCalledOnce();
  await unmount(t);
});

it('não leva a um endereço que não é https', async () => {
  agora.v = um({ certificado: MEU });
  agora.vai = 'javascript:alert(1)';
  const t = mount(Nuvem, { target: document.body });
  await assenta();
  botao('Autorizar no celular')!.click();
  await assenta();
  expect(aba.location.replace).not.toHaveBeenCalled();
  expect(aba.close).toHaveBeenCalled();
  await unmount(t);
});

it('na janela do PIN, oferece o celular e o papel', async () => {
  agora.v = um({ certificado: MEU });
  const pronto = vi.fn();
  const t = mount(Nuvem, { target: document.body, props: { noPin: true, onpronto: pronto } });
  await assenta();
  expect(document.body.textContent).toContain('Nada foi assinado');
  expect(botao('Não uso mais este certificado')).toBeUndefined();
  botao('Assinar no papel desta vez')!.click();
  await assenta();
  expect(foi[0]).toEqual(['POST', '/eu/nuvem/papel', {}]);
  expect(pronto).toHaveBeenCalledOnce();
  await unmount(t);
});

it('sem prestador ligado, a clínica nem fica sabendo', () => {
  expect([mostra(um({ prestadores: [] })), mostra(um()), mostra(um({ prestadores: [], certificado: MEU }))]).toEqual([false, true, true]);
  expect([comeca(um()), comeca(um({ certificado: MEU })), comeca(um({ prestadores: um().prestadores.slice(0, 1) }))]).toEqual(['', 'birdid', 'vidaas']);
  expect([1, 4, 12].map(dizHoras)).toEqual(['1 hora', '4 horas', 'O dia todo']);
  expect(['https://a.com/x', 'http://127.0.0.1:9/x', 'http://a.com/x', 'https:x'].map(podeIr)).toEqual([true, true, false, false]);
});
