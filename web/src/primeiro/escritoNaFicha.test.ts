import { expect, test, vi } from 'vitest';

const { le, pede } = vi.hoisted(() => ({ le: vi.fn(), pede: vi.fn() }));
vi.mock('../nucleo/api', () => ({ le, pede }));
import { ligaEscritos } from './escritoNaFicha';

test('o convênio escrito na planilha vira o da lista só quando o nome é o mesmo', async () => {
  le.mockResolvedValue({ itens: [{ texto: 'UNIMED', fichas: 2100, sugestao: { id: 'u', nome: 'Unimed' } }, { texto: 'Unimed BH', fichas: 3, sugestao: null }] });
  pede.mockResolvedValueOnce({ quantas: 2000, faltam: 100 }).mockResolvedValueOnce({ quantas: 100, faltam: 0 });
  expect(await ligaEscritos()).toBe(2100);
  expect(pede.mock.calls).toEqual(Array(2).fill(['POST', '/convenios/vincular', { texto: 'UNIMED', convenio_id: 'u' }]));
});
