import { expect, it } from 'vitest';
import { enderecoDoDia } from './endereco';

it('o dia fica no endereço, e um pedido que ainda não abriu não se apaga', () => {
  expect(enderecoDoDia('2026-01-05', '2026-01-05', false)).toBe('/agenda');
  expect(enderecoDoDia('2026-01-06', '2026-01-05', false)).toBe('/agenda?dia=2026-01-06');
  // Quem vinha do Ctrl K em outra tela chegava na agenda sem a janela: o endereço era limpo antes de alguém ler.
  expect(enderecoDoDia('2026-01-05', '2026-01-05', true)).toBeNull();
});
