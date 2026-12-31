// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';
import { ErroApi } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import PopAdendo from './PopAdendo.svelte';

/** Adendo assinado não sai do prontuário: se a resposta se perde e a pessoa assina de novo, tem de ser o mesmo. */
let janela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
});
const escreve = (onde: string, v: string): void => {
  const c = document.querySelector<HTMLInputElement>(onde)!;
  c.value = v;
  c.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
};
it('assinar de novo o mesmo texto manda o mesmo número; texto mudado é outro adendo', async () => {
  sessao.eu = { usuario: { id: 'marina', nome: 'Marina', tem_pin: true }, permissoes: [], modulos: [] } as unknown as Eu;
  const foram: { id: string; texto: string }[] = [];
  vi.stubGlobal('fetch', vi.fn(async (_u: string, i: RequestInit) => {
    foram.push(JSON.parse(i.body as string) as { id: string; texto: string });
    return new Response('{}', { status: 201 });
  }));
  // Gravou, e a tela não conseguiu ler de volta: a pessoa vê o erro e tenta outra vez.
  janela = mount(PopAdendo, { target: document.body, props: { atendimento: 'a1', texto: 'Voltar em dez dias', dita: false, de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: () => {}, onassinado: async () => { throw new ErroApi(0, 'sem_conexao', 'Sem conexão'); } } });
  flushSync();
  const assina = async (n: number): Promise<void> => {
    escreve('input[type=password]', '1234');
    document.querySelector<HTMLFormElement>('form')!.requestSubmit();
    await vi.waitUntil(() => foram.length === n && document.querySelector<HTMLInputElement>('input[type=password]')!.value === '');
    flushSync();
  };
  await assina(1);
  await assina(2);
  expect(foram[1]!.id).toBe(foram[0]!.id);
  escreve('textarea', 'Voltar em vinte dias');
  await assina(3);
  expect(foram[2]!.id).not.toBe(foram[0]!.id);
});
