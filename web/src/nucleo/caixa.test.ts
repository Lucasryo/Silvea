import { afterEach, expect, it, vi } from 'vitest';

type Loja = Pick<Storage, 'getItem' | 'setItem' | 'removeItem'>;
const guardado: Record<string, string> = {};
/** Um navegador sem espaço: lê e tira, mas não aceita nada novo. */
const cheio: Loja = { getItem: (k) => guardado[k] ?? null, setItem: () => { throw new Error('QuotaExceededError'); }, removeItem: (k) => void delete guardado[k] };
const bloqueado = (): never => { throw new Error('SecurityError'); };
const troca = (como: () => unknown): void => {
  for (const q of ['localStorage', 'sessionStorage']) Object.defineProperty(globalThis, q, { configurable: true, get: como });
  vi.resetModules();
};
const antes = ['localStorage', 'sessionStorage'].map((q) => [q, Object.getOwnPropertyDescriptor(globalThis, q)] as const);
afterEach(() => {
  for (const [q, d] of antes) if (d) Object.defineProperty(globalThis, q, d); else Reflect.deleteProperty(globalThis, q);
  vi.unstubAllGlobals();
});

it('navegador que bloqueia o que se guarda: vale até a página fechar, e nada quebra', async () => {
  troca(bloqueado);
  const { naAba, noAparelho } = await import('./caixa');
  for (const c of [naAba, noAparelho]) {
    expect([c.le('silvea.a'), c.dura()]).toEqual([null, false]);
    c.poe('silvea.a', '1');
    expect([c.le('silvea.a'), c.chaves('silvea.')]).toEqual(['1', ['silvea.a']]);
    c.tira('silvea.a');
    expect(c.le('silvea.a')).toBe(null);
  }
});
it('navegador cheio: o valor velho não volta no lugar do novo', async () => {
  guardado['silvea.quem'] = 'ana';
  troca(() => cheio);
  const { noAparelho } = await import('./caixa');
  noAparelho.poe('silvea.quem', 'bia');
  expect(noAparelho.le('silvea.quem')).toBe('bia');
  expect(guardado).toEqual({});
});
it('sem onde guardar a trava, recarregar não abre a tela: só a senha de agora há pouco', async () => {
  troca(bloqueado);
  vi.stubGlobal('document', { hidden: false, addEventListener: () => {}, removeEventListener: () => {} });
  vi.doMock('./api', () => ({ le: async () => ({ itens: [{ chave: 'parado_min', valor: '10', cumpre: true }] }) }));
  const { parado } = await import('./parado.svelte');
  await parado.liga('ana');
  expect(parado.travada).toBe(true);
  parado.entrou();
  await parado.liga('ana');
  expect(parado.travada).toBe(false);
  parado.trava();
  expect(parado.travada).toBe(true);
  vi.doUnmock('./api');
});
