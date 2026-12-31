// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest';

/** O histórico do navegador, com os passos de verdade: o de mentira não anda para trás. */
let passos: { estado: unknown; onde: string }[] = [];
let em = 0;
const poe = (onde: string): void => void Object.defineProperty(window, 'location', { value: new URL(onde, 'http://lumiar.localhost'), configurable: true });
const anda = (n: number): void => {
  em += n;
  poe(passos[em]!.onde);
  dispatchEvent(Object.assign(new Event('popstate'), { state: passos[em]!.estado }));
};
beforeEach(() => {
  document.body.innerHTML = '';
  passos = [{ estado: null, onde: '/hoje' }];
  em = 0;
  poe('/hoje');
  vi.stubGlobal('history', {
    get state() {
      return passos[em]!.estado;
    },
    pushState(estado: unknown, _: string, onde: string) {
      passos = [...passos.slice(0, em + 1), { estado, onde }];
      em++;
      poe(onde);
    },
    go: (n: number) => anda(n),
  });
});
function janela(): { fechou: ReturnType<typeof vi.fn> } {
  const d = document.createElement('dialog');
  d.setAttribute('open', '');
  const fechou = vi.fn((e: Event) => e.preventDefault());
  d.addEventListener('cancel', fechou);
  document.body.append(d);
  return { fechou };
}

it('voltar com janela aberta fecha a janela, e a tela fica; sem janela, volta a tela', async () => {
  // Uma vez só: cada roteador ouve a página inteira, e dois brigariam.
  const { rota } = await import('./rota.svelte');
  rota.vai('/pacientes');
  const { fechou } = janela();
  anda(-1);
  expect([fechou.mock.calls.length, rota.caminho, location.pathname, passos.length]).toEqual([1, '/pacientes', '/pacientes', 2]);
  document.body.innerHTML = '';
  anda(-1);
  expect(rota.caminho).toBe('/hoje');
  // Para a frente também.
  anda(1);
  expect(rota.caminho).toBe('/pacientes');
});
