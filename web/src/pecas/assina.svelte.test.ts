// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import PopAssina from './PopAssina.svelte';

/** A janela de assinar com toque de verdade: o que precisa acontecer antes de o PIN abrir. */
let peca: Record<string, unknown> | undefined;
const nada = (): void => {};
function abre(p: object): void {
  peca = mount(PopAssina, { target: document.body, props: { titulo: 'Assinar a receita', sub: '', nota: '', ok: 'Nenhum aviso', faltas: [], avisos: [], fora: [], vazia: false, de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: nada, ontroca: nada, onabre: nada, onassina: async () => {}, onpronto: nada, ...p } as never });
  flushSync();
}
const pin = (): HTMLInputElement => document.querySelector<HTMLInputElement>('input[type="password"]')!;
const botao = (t: string): HTMLButtonElement => [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent.trim() === t)!;
function escreve(c: HTMLInputElement | HTMLTextAreaElement, t: string): void {
  c.value = t;
  c.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}
beforeEach(() => {
  sessao.eu = { permissoes: [], modulos: [], usuario: { id: 'u', tem_pin: true } } as unknown as Eu;
  vi.stubGlobal('scrollTo', nada);
});
afterEach(() => {
  if (peca) void unmount(peca);
  peca = undefined;
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('dose improvável: o PIN só abre com o número digitado de novo, e a frase fica ao lado', () => {
  abre({ itens: [{ chave: 'a', nome: 'Losartana 50 mg', frase: '40 comprimidos por dia', nota: 'em jejum', total: '40 comprimidos', trecho: 'Losartana 4 comprimidos por dia' }], avisos: [{ id: 'dose:x', chave: 'a', nome: 'Losartana', texto: 'está escrito 40 comprimidos por vez.', trava: false, digita: [{ pergunta: 'Quantos comprimidos por vez?', certo: 40 }] }] });
  expect(document.body.textContent).toContain('40 comprimidos por dia');
  expect(document.querySelector('ol[aria-label="O que vai no papel"]')!.textContent).toMatch(/Losartana 50 mg.*40 comprimidos.*40 comprimidos por dia.*em jejum.*Na consulta.*4 comprimidos por dia/);
  expect([pin().disabled, document.querySelector('input[type="checkbox"]')]).toEqual([true, null]);
  const c = document.querySelector<HTMLInputElement>('input[inputmode="decimal"]')!;
  escreve(c, '4');
  expect(pin().disabled).toBe(true);
  expect(document.body.textContent).toContain('A receita diz outro número');
  escreve(c, '40');
  expect(pin().disabled).toBe(false);
});
it('ritmo impossível: reescrever vem primeiro, manter pede dez letras, e nada fala de alergia nem de trocar o remédio', () => {
  const foi: string[] = [];
  abre({ avisos: [{ id: 'dose:x', chave: 'a', nome: 'Dipirona', texto: 'está escrito “de 03 em 01 horas”.', trava: true }], onabre: (k: string) => foi.push(k) });
  expect(document.body.textContent).toContain('Este ritmo não parece possível');
  expect(document.body.textContent).not.toMatch(/alergia|Trocar o remédio/i);
  botao('Manter e justificar').click();
  flushSync();
  escreve(document.querySelector('textarea')!, '. . . . . . . . . .');
  expect(pin().disabled).toBe(true);
  escreve(document.querySelector('textarea')!, 'dose de ataque na sala');
  expect(pin().disabled).toBe(false);
  expect(botao('Reescrever')).toBeTruthy();
});
it('texto e campo diferentes pedem ciência, com o caminho de reescrever', () => {
  abre({ avisos: [{ id: 'nao_bate:x', chave: 'a', nome: 'Dipirona', texto: 'o texto diz 2 por dia, e os campos dizem 8 por dia.', trava: false }] });
  expect(pin().disabled).toBe(true);
  expect(botao('Reescrever')).toBeTruthy();
  document.querySelector<HTMLInputElement>('input[type="checkbox"]')!.click();
  flushSync();
  expect(pin().disabled).toBe(false);
});
it('dois remédios no nome: separar resolve, e enquanto espera o PIN não abre', () => {
  const foi: string[] = [];
  abre({ misturados: [{ chave: 'a', nome: 'Dipirona 500 mg', outro: 'amoxicilina 500 mg', noNome: true }], onsepara: (k: string) => foi.push(k) });
  expect(document.body.textContent).toContain('Há dois remédios no nome: Dipirona 500 mg e amoxicilina 500 mg');
  botao('Separar em dois itens').click();
  expect([foi, pin().disabled]).toEqual([['a'], true]);
});
it('alergia escrita e não registrada segura o PIN, e a janela não diz que está tudo certo', () => {
  abre({ espera: true });
  expect(pin().disabled).toBe(true);
  expect(document.body.textContent).not.toContain('Nenhum aviso');
});
