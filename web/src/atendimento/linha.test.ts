import { beforeEach, expect, it, vi } from 'vitest';
import type { Alergia, AlergiaContada, PassoDaLinha } from '../nucleo/tipos';

const levas: Record<string, { itens: PassoDaLinha[]; cursor: string | null }> = {};
const le = vi.fn(async (u: string) => levas[u.split('cursor=')[1] ?? '']!);
vi.mock('../nucleo/api', () => ({ le, busca: (o: { cursor?: string | null }) => (o.cursor ? `?cursor=${o.cursor}` : '') }));
const { alergiaContada, consultasDe } = await import('./linha');
beforeEach(() => void le.mockClear());

const contou = (...s: string[]): AlergiaContada[] => s.map((substancia, i) => ({ id: String(i), substancia, reacao: null, em: '2026-12-27T12:00:00Z' }));
const ficha = (...s: string[]): Alergia[] => s.map((substancia, i) => ({ id: String(i), substancia, reacao: null, gravidade: 'desconhecida', registrada_em: '2026-12-01T12:00:00Z' }));

it('aponta o que a pessoa contou e a ficha não tem', () => {
  expect(alergiaContada(contou('Dipirona'), [])).toBe('Dipirona');
  expect(alergiaContada(contou('Penicilina', 'Látex'), ficha('penicilina'))).toBe('Látex');
});
it('cala quando já está na ficha, com ou sem acento, e quando ninguém contou', () => {
  expect(alergiaContada(contou('Latex'), ficha('Látex'))).toBeUndefined();
  expect(alergiaContada([], ficha('Iodo'))).toBeUndefined();
});

const passo = (id: string, tipo: PassoDaLinha['tipo'], situacao: string): PassoDaLinha => ({ id, tipo, situacao, quando: '2026-11-04T12:00:00Z', profissional: 'Marina', resumo: '' }) as PassoDaLinha;
const receitas = (n: number, de = 0): PassoDaLinha[] => Array.from({ length: n }, (_, i) => passo(`r${de + i}`, 'receita', 'assinada'));
it('acha a consulta que ficou atrás de muitas receitas', async () => {
  levas[''] = { itens: [passo('agora', 'atendimento', 'aberto'), ...receitas(29)], cursor: 'a' };
  levas['a'] = { itens: receitas(30, 29), cursor: 'b' };
  levas['b'] = { itens: [passo('antes', 'atendimento', 'encerrado')], cursor: null };
  expect((await consultasDe('p', 'agora')).map((x) => x.id)).toEqual(['antes']);
});
it('com a consulta na primeira leva, lê só ela', async () => {
  levas[''] = { itens: [passo('antes', 'atendimento', 'encerrado'), ...receitas(29)], cursor: 'a' };
  expect(await consultasDe('p')).toHaveLength(1);
  expect(le).toHaveBeenCalledTimes(1);
});
it('sem consulta em leva nenhuma, é a primeira vez mesmo', async () => {
  levas[''] = { itens: [passo('agora', 'atendimento', 'aberto'), ...receitas(29)], cursor: 'a' };
  levas['a'] = { itens: receitas(3, 29), cursor: null };
  expect(await consultasDe('p', 'agora')).toEqual([]);
});
