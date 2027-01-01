import { beforeEach, expect, it, vi } from 'vitest';

const { fichas, mandou } = vi.hoisted(() => ({ fichas: {} as Record<string, unknown>, mandou: [] as [string, string, unknown][] }));
vi.mock('../nucleo/api', () => ({
  le: async (r: string) => fichas[r],
  pede: async (m: string, r: string, c: unknown) => (mandou.push([m, r, c]), c),
  ehErro: () => false,
  recado: String,
}));
import { guardaCpf } from './cpf';

beforeEach(() => {
  mandou.length = 0;
  fichas['/pacientes/p'] = { id: 'p', nome: 'Téo Coelho', versao: 3 };
  fichas['/pacientes/p/ficha'] = { versao: 7, responsavel_nome: 'Nair Coelho', responsavel_cpf: null };
});
it('o CPF de quem é atendido vai na ficha dele', async () => {
  await guardaCpf('p', 'Téo Coelho', '529.982.247-25');
  expect(mandou).toEqual([['PATCH', '/pacientes/p', { versao: 3, cpf: '529.982.247-25' }]]);
});
it('o do responsável vai no lugar do responsável', async () => {
  await guardaCpf('p', 'Nair Coelho', '529.982.247-25');
  expect(mandou).toEqual([['PATCH', '/pacientes/p/ficha', { responsavel_cpf: '529.982.247-25', versao: 7 }]]);
});
it('sem saber de quem é, não grava em ninguém', async () => {
  await expect(guardaCpf('p', 'Outra Pessoa', '529.982.247-25')).rejects.toThrow('confira quem é Outra Pessoa');
  expect(mandou).toEqual([]);
});
