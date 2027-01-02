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
    replaceState(estado: unknown, _: string, onde: string) {
      passos[em] = { estado, onde };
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

it('com mudança por guardar, sair pergunta antes: pelo menu e por Voltar, e só segue quando a pessoa deixa', async () => {
  const { rota } = await import('./rota.svelte');
  document.body.innerHTML = '';
  rota.vai('/convenios');
  rota.vai('/convenios/v1/regras');
  const perguntas: (() => void)[] = [];
  const solta = rota.segura((segue) => perguntas.push(segue));
  // A busca dentro da mesma tela não é saída.
  rota.vai('/convenios/v1/regras?em=preco', true);
  expect([perguntas.length, rota.caminho]).toEqual([0, '/convenios/v1/regras']);
  rota.vai('/hoje');
  expect([perguntas.length, rota.caminho]).toEqual([1, '/convenios/v1/regras']);
  anda(-1);
  expect([perguntas.length, rota.caminho, location.pathname]).toEqual([2, '/convenios/v1/regras', '/convenios/v1/regras']);
  perguntas[1]!();
  expect(rota.caminho).toBe('/convenios');
  solta();
  rota.vai('/hoje');
  expect(rota.caminho).toBe('/hoje');

  // Sem internet, quem desenha a tela segura a pessoa: pelo toque e pelo voltar do navegador, com como ir assim mesmo.
  rota.vai('/hoje');
  rota.vai('/atendimento/a1');
  let vai: (() => void) | undefined;
  const livra = rota.guarda((_, f) => ((vai = f), true));
  rota.vai('/receita');
  expect([rota.caminho, location.pathname]).toEqual(['/atendimento/a1', '/atendimento/a1']);
  vai!();
  expect(rota.caminho).toBe('/receita');
  anda(-1);
  expect([rota.caminho, location.pathname]).toEqual(['/receita', '/receita']);
  vai!();
  expect([rota.caminho, location.pathname]).toEqual(['/atendimento/a1', '/atendimento/a1']);
  livra();
});
