import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { ErroApi } from './api';
import { Leitura } from './leitura.svelte';

beforeEach(() => void vi.useFakeTimers());
afterEach(() => void vi.useRealTimers());
const caiu = new ErroApi(0, 'sem_conexao', 'Sem conexão.');

it('vazio só vale como resposta depois de ler', async () => {
  const l = new Leitura<string[]>(() => Promise.resolve([]));
  expect([l.estado, l.valor]).toEqual(['lendo', undefined]);
  await l.le();
  expect([l.estado, l.valor]).toEqual(['pronto', []]);
});
it('falhou, diz que não leu e volta sozinha quando dá', async () => {
  let bom = false;
  const f = vi.fn(() => (bom ? Promise.resolve(['Dipirona']) : Promise.reject(caiu)));
  const l = new Leitura(f);
  await l.le();
  expect([l.estado, l.valor]).toEqual(['falhou', undefined]);
  await vi.advanceTimersByTimeAsync(8000);
  expect([l.estado, f.mock.calls.length > 1]).toEqual(['falhou', true]);
  bom = true;
  await vi.advanceTimersByTimeAsync(130_000);
  expect([l.estado, l.valor]).toEqual(['pronto', ['Dipirona']]);
  const vezes = f.mock.calls.length;
  await vi.advanceTimersByTimeAsync(600_000);
  expect(f.mock.calls.length).toBe(vezes);
});
it('a internet voltou: não espera o relógio, e quem já leu não lê de novo', async () => {
  const f = vi.fn<() => Promise<number>>().mockRejectedValueOnce(caiu).mockResolvedValue(1);
  const l = new Leitura(f);
  await l.le();
  l.acorda();
  await vi.advanceTimersByTimeAsync(0);
  expect(l.estado).toBe('pronto');
  l.acorda();
  expect(f).toHaveBeenCalledTimes(2);
});
it('tocar em tentar de novo mostra que está lendo, e recusa não se repete sozinha', async () => {
  const f = vi.fn(() => Promise.reject<number>(new ErroApi(403, 'sem_permissao', 'Sem acesso.')));
  const l = new Leitura(f);
  await l.le();
  await vi.advanceTimersByTimeAsync(600_000);
  expect(f).toHaveBeenCalledTimes(1);
  const vai = l.le();
  expect(l.estado).toBe('lendo');
  await vai;
  expect(l.estado).toBe('falhou');
});
it('a resposta atrasada não passa por cima da nova, nem chega depois de largar', async () => {
  const solta: ((v: string) => void)[] = [];
  const l = new Leitura(() => new Promise<string>((ok) => solta.push(ok)));
  const [a, b] = [l.le(), l.le()];
  solta[1]!('nova');
  solta[0]!('velha');
  await Promise.all([a, b]);
  expect(l.valor).toBe('nova');
  const c = l.le();
  l.larga();
  solta[2]!('tarde');
  await c;
  expect(l.valor).toBe('nova');
});
it('quem já tinha lido e falha ao reler diz que não sabe mais', async () => {
  const f = vi.fn<() => Promise<number>>().mockResolvedValueOnce(1).mockRejectedValue(caiu);
  const l = new Leitura(f);
  await l.le();
  await l.le();
  expect([l.estado, l.valor]).toEqual(['falhou', 1]);
  l.larga();
});
