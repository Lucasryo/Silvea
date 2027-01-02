// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Campo, Caso } from './caso.svelte';

vi.mock('../nucleo/sessao.svelte', () => ({ aoVivo: { ouve: () => () => {} }, sessao: { hoje: '2026-12-21', pode: () => true, tem: () => true, eu: null, fuso: 'America/Sao_Paulo' } }));
const { default: Editor } = await import('./Editor.svelte');

let janela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
});
describe('trocar só a hora no cartão', () => {
  it.each([
    ['a hora dita não está livre', { dia: { v: '2027-01-13', trecho: '' }, hora: { v: 960, trecho: '' } }, null, '2027-01-13', '16:00'],
    ['já há um dia escolhido', { dia: { v: '2027-01-13', trecho: '' } }, { dia: '2027-01-15', min: 600 }, '2027-01-15', '10:00'],
    ['ninguém disse o dia', {}, null, '2026-12-21', '09:00'],
  ])('%s: o dia fica', (_, p, v, dia, hora) => {
    const muda = vi.fn(async (_k: string, _v: unknown, _t: string) => {});
    const campo: Campo = { k: 'quando', nome: 'Quando', jeito: 'quando', v, t: '', de: '' };
    janela = mount(Editor, { target: document.body, props: { caso: { p, muda } as unknown as Caso, campo, onpronto: () => {} } });
    flushSync();
    expect([...document.querySelectorAll('input')].map((x) => x.value)).toEqual([dia, hora]);
    const h = document.querySelector<HTMLInputElement>('input[type="time"]')!;
    h.value = '11:30';
    h.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    document.querySelector('form')!.dispatchEvent(new SubmitEvent('submit', { cancelable: true, bubbles: true }));
    expect(muda.mock.calls[0]?.slice(0, 2)).toEqual(['quando', { dia, min: 690 }]);
  });
});
