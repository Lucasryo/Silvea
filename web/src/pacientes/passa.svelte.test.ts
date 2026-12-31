// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Anexo } from './exames';
import PopArquivo from './PopArquivo.svelte';

/** Passar as fotos com a seta: só a que está na tela desce. As que ficaram para trás largam a internet. */
const foto = (n: number): Anexo => ({ id: `f${n}`, paciente_id: 'p', tipo: 'foto', titulo: `Foto ${n}`, feito_em: '2026-12-21', situacao: 'pronto', formato: 'jpg', tamanho: 4_000_000, enviado_por: 'marina', enviado_por_nome: 'Dra. Marina Falcão', enviado_em: '2026-12-21T13:20:00Z', recente: false, excluido_em: null, excluido_motivo: null, versao: 1 }) as Anexo;
interface Ida { id: string; chega: () => void; cai: () => void; largada: boolean }
let idas: Ida[];
let pop: Record<string, unknown>;
const passa = async (): Promise<void> => {
  for (let i = 0; i < 10; i++) await new Promise((ok) => setTimeout(ok, 0));
  flushSync();
};
const seta = (key: string): void => {
  document.body.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
  flushSync();
};
const descendo = (): string[] => idas.filter((x) => !x.largada).map((x) => x.id);

beforeEach(() => {
  idas = [];
  vi.stubGlobal('fetch', (u: string, o?: RequestInit) => {
    const id = /anexos\/(\w+)\//.exec(u)?.[1] ?? u;
    return new Promise<Response>((ok, nao) => {
      const x: Ida = { id, largada: false, chega: () => ok(new Response(new Uint8Array([0xff, 0xd8, 0xff, 0xe0]))), cai: () => nao(new TypeError('caiu')) };
      idas.push(x);
      o?.signal?.addEventListener('abort', () => {
        x.largada = true;
        nao(new DOMException('', 'AbortError'));
      });
    });
  });
  const itens = Array.from({ length: 200 }, (_, n) => foto(n));
  pop = mount(PopArquivo, { target: document.body, props: { paciente: 'p', itens, i: 0, de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: () => {}, onmudou: () => {} } });
  flushSync();
});
afterEach(() => {
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
});

it('dez setas seguidas: desce uma foto, e não onze', async () => {
  for (let i = 0; i < 10; i++) seta('ArrowRight');
  await passa();
  expect(descendo()).toEqual(['f10']);
  // O que foi largado não vira recado de erro por cima da foto certa.
  expect(document.querySelector('.palco .erro')).toBeNull();
  idas.at(-1)!.chega();
  await passa();
  expect(document.querySelector('.palco img')?.getAttribute('alt')).toBe('Foto 10');
  await unmount(pop);
});
it('fechar larga o que descia, e queda de verdade continua dita', async () => {
  idas[0]!.cai();
  await passa();
  expect(document.querySelector('.palco .erro')?.textContent).toContain('Sem conexão');
  seta('ArrowRight');
  await unmount(pop);
  expect(descendo()).toEqual([]);
});
