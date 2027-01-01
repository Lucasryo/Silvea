// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, expect, it, vi } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import PopLink from '../pecas/PopLink.svelte';

/** O link do celular se abre com a data de nascimento. Faltou, ela se escreve na própria janela, e o link sai em seguida. */
vi.setConfig({ testTimeout: 30_000 });
const espera = <T>(acha: () => T): Promise<NonNullable<T>> => vi.waitUntil(acha, { timeout: 10_000 }) as Promise<NonNullable<T>>;
let janela: Record<string, unknown> | undefined;
afterEach(async () => {
  if (janela) await unmount(janela);
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('sem nascimento, a janela pergunta, guarda na ficha e cria o link', async () => {
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.open = true; };
  Element.prototype.animate ??= (() => ({ cancel: () => {}, finished: Promise.resolve(), onfinish: null })) as unknown as Element['animate'];
  sessao.eu = { permissoes: ['EditarPaciente', 'VerFichaPaciente'], modulos: [], clinica: { fuso: 'America/Sao_Paulo' }, usuario: { id: 'u' } } as unknown as Eu;
  const foi: [string, string, unknown][] = [];
  let nascimento: string | null = null;
  const j = (o: unknown, status = 200): Response => new Response(JSON.stringify(o), { status, headers: { 'content-type': 'application/json' } });
  vi.stubGlobal('fetch', async (u: RequestInfo | URL, o?: RequestInit) => {
    const r = String(u instanceof Request ? u.url : u), corpo = o?.body ? (JSON.parse(String(o.body)) as Record<string, unknown>) : null;
    foi.push([o?.method ?? 'GET', r.replace(/^.*?\/(?=links|pacientes)/, '/'), corpo]);
    if (r.endsWith('/links')) return nascimento ? j({ url: 'https://x.exemplo/p/abc', expira_em: '2027-01-10T03:00:00Z' }) : j({ erro: { codigo: 'falta_nascimento', mensagem: 'Preencha a data de nascimento na ficha.' } }, 422);
    if (o?.method === 'PATCH') nascimento = String(corpo?.nascimento);
    return j({ id: 'n', nome: 'Nair Coelho', nascimento, versao: 7 });
  });
  const nada = (): void => {};
  janela = mount(PopLink, { target: document.body, props: { assunto: 'receita', id: 'r1', paciente: 'n', nome: 'Nair Coelho', de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: nada } });
  const dia = await espera(() => document.querySelector<HTMLInputElement>('input[type="date"]'));
  dia.value = '1968-05-14';
  dia.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
  [...document.querySelectorAll('button')].find((b) => b.textContent.includes('Guardar e criar o link'))!.click();
  await espera(() => [...document.querySelectorAll('button')].find((b) => b.textContent.includes('Copiar o endereço')));
  expect(foi.find(([m]) => m === 'PATCH')).toEqual(['PATCH', '/pacientes/n', { nascimento: '1968-05-14', versao: 7 }]);
});
