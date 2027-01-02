// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';

const { agora } = vi.hoisted(() => ({ agora: { v: {} as unknown } }));
vi.mock('../nucleo/avisos.svelte', () => ({ avisos: { mostra: () => undefined } }));
vi.mock('../nucleo/sessao.svelte', () => ({ sessao: { fuso: 'America/Sao_Paulo', eu: { usuario: { tem_pin: true } }, pode: () => true } }));
vi.mock('../areas/palavras.svelte', () => ({ pal: { receita: true } }));
vi.mock('../nucleo/api', async (original) => ({ ...(await original<typeof import('../nucleo/api')>()), le: async () => agora.v, pede: async () => agora.v }));
import { ErroApi } from '../nucleo/api';
import Pin from '../pecas/Pin.svelte';

const MEU = { id: 'c', titular: 'MARINA FALCÃO', documento: '***.444.777-**', emissor: 'AC', vale_ate: '2027-12-01T00:00:00Z', prestador: 'vidaas', nome: 'VIDaaS' };
/** Espera o que se quer ver, e não um tempo fixo: com a máquina cheia, a peça da nuvem demora a chegar. */
const ate = async (viu: () => boolean): Promise<void> =>
  vi.waitFor(() => { flushSync(); if (!viu()) throw new Error('ainda não'); }, { timeout: 4000, interval: 10 });
const texto = (): string => document.body.textContent ?? '';
let peca: ReturnType<typeof mount> | undefined;
afterEach(() => void (peca && unmount(peca)));
async function erra(codigo: string, rotulo?: string): Promise<void> {
  agora.v = { prestadores: [{ id: 'vidaas', nome: 'VIDaaS', como: 'Abra o VIDaaS.' }], horas: [1, 4, 12], estado: 'nenhuma', prestador: null, nome: null, vale_ate: null, certificado: MEU };
  peca = mount(Pin, { target: document.body, props: { acao: 'Assinar', ...(rotulo ? { rotulo } : {}), onassina: () => Promise.reject(new ErroApi(422, codigo, 'recado do servidor')) } });
  flushSync();
  const c = document.querySelector<HTMLInputElement>('.casas input')!;
  c.value = '2468';
  c.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
  document.querySelector('form')!.dispatchEvent(new SubmitEvent('submit', { bubbles: true, cancelable: true }));
  await ate(() => texto().includes('recado do servidor'));
}

it('faltou o sim no celular: a janela do PIN mostra como autorizar, e não treme', async () => {
  await erra('nuvem_autoriza');
  await ate(() => texto().includes('Falta o seu sim no celular'));
  expect(document.body.textContent).toContain('recado do servidor');
  expect(document.body.textContent).toContain('Falta o seu sim no celular');
  expect(document.body.textContent).toContain('Assinar no papel desta vez');
  expect(document.querySelector('.treme')).toBeNull();
});
/** Dá à peça da nuvem o tempo de chegar, para a negativa valer. */
const chegaria = async (): Promise<void> => void (await import('./Nuvem.svelte'), await new Promise((r) => setTimeout(r, 30)), flushSync());
it('PIN errado treme, e não fala do celular', async () => {
  await erra('pin_errado');
  await chegaria();
  expect(document.querySelector('.treme')).not.toBeNull();
  expect(document.body.textContent).not.toContain('sim no celular');
});
it('PIN de outra pessoa não oferece o celular de quem está na tela', async () => {
  await erra('nuvem_autoriza', 'PIN de quem confere');
  await chegaria();
  expect(document.body.textContent).not.toContain('sim no celular');
});
