// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest';

const { escreveu } = vi.hoisted(() => ({ escreveu: { agora: false } }));
vi.mock('../nucleo/pecaVelha', () => ({ temTrabalho: () => escreveu.agora }));
import { ouveVoltar } from './voltar';

let passos: unknown[] = [];
let em = 0;
let valeu: boolean[] = [];
let muda: () => boolean = () => true;
const anda = (n: number): void => {
  em += n;
  valeu.push(muda());
};
const toca = (): void => {
  passos = [...passos.slice(0, em + 1), null];
  anda(1);
};
beforeEach(() => {
  document.body.innerHTML = '';
  [passos, em, valeu, escreveu.agora] = [[null], 0, [], false];
  vi.stubGlobal('history', {
    get state() {
      return passos[em];
    },
    replaceState: (e: unknown) => void (passos[em] = e),
    go: (n: number) => anda(n),
  });
  muda = ouveVoltar();
});

it('voltar com a janela escrita desfaz o passo e pede para ela se fechar', () => {
  toca();
  const janela = document.createElement('dialog');
  janela.setAttribute('open', '');
  const fecha = vi.fn();
  janela.addEventListener('cancel', fecha);
  document.body.append(janela);
  escreveu.agora = true;
  anda(-1);
  expect([em, fecha.mock.calls.length, valeu.includes(false)]).toEqual([1, 1, true]);
  // O link de dentro da janela segue: quem tocou nele quis ir.
  toca();
  expect([em, valeu.at(-1)]).toEqual([2, true]);
});
it('janela sem nada escrito, ou nenhuma janela: a tela volta', () => {
  toca();
  document.body.append(Object.assign(document.createElement('dialog'), { open: true }));
  anda(-1);
  expect([em, valeu]).toEqual([0, [true, true]]);
  anda(1);
  expect([em, valeu.at(-1)]).toEqual([1, true]);
});
