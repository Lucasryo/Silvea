// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Trava from './Trava.svelte';

let peca: Record<string, unknown> | null = null;
afterEach(async () => {
  if (peca) await unmount(peca);
  peca = null;
  sessao.eu = null;
});
function trava(tem_pin: boolean): string {
  sessao.eu = { usuario: { id: 'rosa', nome: 'Rosa Exemplo', email: 'rosa@exemplo.exemplo', tem_pin }, permissoes: [], modulos: [] } as unknown as Eu;
  peca = mount(Trava, { target: document.body, props: { aberta: false } });
  flushSync();
  return document.body.textContent ?? '';
}

describe('a tela travada', () => {
  it('pede o PIN a quem tem PIN, e a senha segue à mão', () => {
    const t = trava(true);
    expect(t).toContain('PIN de Rosa');
    expect(t).toContain('Usar a senha');
  });
  it('de quem nunca criou o PIN pede só a senha', () => {
    const t = trava(false);
    expect(t).toContain('Senha de Rosa');
    expect(t).not.toContain('PIN');
  });
});
