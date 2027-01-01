import { beforeEach, expect, test, vi } from 'vitest';
import { naAba } from '../nucleo/caixa';
import type { Catalogo } from '../salas/catalogo.svelte';
import { PRECO } from './espera';
import { guardaDito } from './precoDito';

const casa = (da = true): { c: Catalogo; muda: ReturnType<typeof vi.fn> } => {
  const muda = vi.fn(() => Promise.resolve(da));
  return { c: { em: () => [{ id: 'r', nome: 'Retorno', preco: 0 }, { id: 'c', nome: 'Consulta', preco: null }], muda } as unknown as Catalogo, muda };
};
beforeEach(() => naAba.tira(PRECO));

test('o preço dito na espera vale sem outro toque, no primeiro serviço sem preço', async () => {
  naAba.poe(PRECO, '350,50');
  const { c, muda } = casa();
  await guardaDito(c);
  expect(muda.mock.calls[0]!.slice(0, 3)).toEqual(['tipos', expect.objectContaining({ id: 'c' }), { preco: 35050 }]);
  expect(naAba.le(PRECO)).toBe(null);
});
test('o que não se lê ou não se guarda continua esperando no passo', async () => {
  for (const [dito, da] of [['trezentos', true], ['350', false]] as const) {
    naAba.poe(PRECO, dito);
    await guardaDito(casa(da).c);
    expect(naAba.le(PRECO)).toBe(dito);
  }
  naAba.tira(PRECO);
  const { c, muda } = casa();
  await guardaDito(c);
  expect(muda).not.toHaveBeenCalled();
});
