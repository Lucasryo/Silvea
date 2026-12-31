import { expect, it, vi } from 'vitest';

vi.hoisted(() => {
  const ouve = { addEventListener: () => {} };
  Object.assign(globalThis, ouve, { location: { pathname: '/', search: '' }, document: { ...ouve, hidden: false } });
});
import { deSempre, quemRecebe } from './tarefas';

const g = (id: string) => ({ id, nome: id });
it('o pedido novo já vem com quem recebeu o último, pessoa ou cargo', () => {
  const t = (de: string, para: string | null, cargo: 'Recepcao' | null, h: number) => ({ de: g(de), para: para ? g(para) : null, para_cargo: cargo, criada_em: `2026-01-05T${String(h).padStart(2, '0')}:00:00Z` });
  expect(deSempre([t('eu', 'bia', null, 9), t('eu', 'davi', null, 11), t('bia', 'nico', null, 12)], 'eu')).toEqual({ para: 'davi' });
  expect(deSempre([t('eu', 'bia', null, 9), t('eu', null, 'Recepcao', 10)], 'eu')).toEqual({ para_cargo: 'Recepcao' });
  // O que anotei para mim não é pedido.
  expect(deSempre([t('eu', null, null, 9), t('eu', 'eu', null, 10)], 'eu')).toEqual({});
});
it('a passagem já vem com quem recebeu a minha última', () => {
  const p = (de: string, para: string, dia: number) => ({ de: g(de), para: g(para), criada_em: `2026-01-0${dia}T18:00:00Z` });
  expect(quemRecebe([p('eu', 'bia', 3), p('eu', 'paula', 5), p('bia', 'eu', 6)], 'eu')).toBe('paula');
  expect(quemRecebe([p('bia', 'eu', 6)], 'eu')).toBeUndefined();
});
