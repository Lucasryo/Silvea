import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { envia, mandaTrecho, PARADO } from './envio';

/** Um pedido que faz só o que o teste manda. */
class Pedido {
  static ultimo: Pedido;
  upload: { onprogress?: (e: object) => void; onload?: () => void } = {};
  status = 0;
  responseText = '';
  onload?: () => void;
  onabort?: () => void;
  onloadend?: () => void;
  constructor() {
    Pedido.ultimo = this;
  }
  open(): void {}
  setRequestHeader(): void {}
  getResponseHeader = (): null => null;
  send(): void {}
  abort(): void {
    this.onabort?.();
    this.onloadend?.();
  }
  chega(status: number, texto: string): void {
    Object.assign(this, { status, responseText: texto });
    this.onload?.();
    this.onloadend?.();
  }
}
beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('XMLHttpRequest', Pedido);
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});
const manda = (): Promise<unknown> => envia('/pacientes/1/anexos/enviar', new Blob(['x'])).catch((e: Error) => e.message);
const CAIU = 'A conexão caiu no meio do envio. Tente de novo.';

it('internet que para sem cair: o envio desiste e diz', async () => {
  const p = manda();
  vi.advanceTimersByTime(PARADO.subindo - 1);
  Pedido.ultimo.upload.onprogress!({ lengthComputable: true, loaded: 1, total: 2 });
  vi.advanceTimersByTime(PARADO.subindo);
  expect(await p).toBe(CAIU);
});
it('depois de subir, o servidor tem tempo para conferir o arquivo', async () => {
  const p = manda();
  Pedido.ultimo.upload.onload!();
  vi.advanceTimersByTime(PARADO.subindo * 3);
  Pedido.ultimo.chega(200, '{"id":"a"}');
  expect(await p).toEqual({ id: 'a' });
});
it('resposta cortada no meio vira erro, e não envio sem fim', async () => {
  const p = manda();
  Pedido.ultimo.chega(200, '{"id":"');
  expect(await p).toBe(CAIU);
});

/** Antes, acesso vencido no meio da consulta jogava fora tudo o que o microfone ouvisse dali em diante. */
it.each([
  [204, 'foi'],
  [401, 'sem_sessao'],
  [408, 'de_novo'],
  [429, 'de_novo'],
  [503, 'de_novo'],
  [413, 'recusado'],
  [422, 'recusado'],
])('resposta %i: %s', async (status, sorte) => {
  vi.stubGlobal('fetch', () => Promise.resolve(new Response(null, { status })));
  expect(await mandaTrecho('/x', 'som')).toBe(sorte);
});
it('internet parada não segura o trecho para sempre', async () => {
  vi.stubGlobal('fetch', (_u: string, i: RequestInit) => new Promise((_, nao) => i.signal!.addEventListener('abort', () => nao(new Error('parou')))));
  const r = mandaTrecho('/x', 'som');
  await vi.advanceTimersByTimeAsync(30_000);
  expect(await r).toBe('de_novo');
});
