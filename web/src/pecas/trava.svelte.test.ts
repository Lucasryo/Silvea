// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Trava from './Trava.svelte';

/** Quem abriu a clínica pelo site ainda não tem PIN. A tela travada não pode pedir um que nunca existiu. */
let tela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (tela) await unmount(tela);
  tela = undefined;
  document.body.innerHTML = '';
});
const abre = (tem_pin: boolean): string => {
  sessao.eu = { usuario: { id: 'lia', nome: 'Lia Prado', email: 'lia@exemplo.test', tem_pin }, permissoes: [], modulos: [] } as unknown as Eu;
  tela = mount(Trava, { target: document.body, props: { aberta: true } });
  flushSync();
  return document.body.textContent;
};
it('sem PIN, a tela travada já pede a senha e não oferece o PIN', () => {
  const t = abre(false);
  expect(t).toContain('Senha de Lia');
  expect(t).not.toContain('PIN');
});
it('com PIN, pede o PIN e deixa usar a senha', () => {
  const t = abre(true);
  expect(t).toContain('PIN de Lia');
  expect(t).toContain('Usar a senha');
});
