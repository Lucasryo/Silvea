import { describe, expect, it } from 'vitest';
import type { Modulo } from '../nucleo/tipos';
import { aparece, dizQuem, faltam, filtra, funciona, param, quemDe, usoDe } from './regra';

const m = (id: string, x: Partial<Modulo> = {}): Modulo => ({ grupo: 'agenda', id, nome: id, texto: '', padrao: 'desligado', depende: null, estado: 'desligado', cargos: [], usuarios: [], porcentagem: 100, versao: 0, ...x });

describe('módulos', () => {
  const v = [m('zap'), m('pix', { depende: 'zap' }), m('sinal', { depende: 'pix' }), m('tele', { padrao: 'em_breve', grupo: 'espec' })];
  it('liga primeiro o que está embaixo', () => {
    expect(faltam(v, v[2]!).map((x) => x.id)).toEqual(['zap', 'pix']);
  });
  it('diz quem para junto, inclusive o neto', () => {
    const l = v.map((x) => ({ ...x, estado: x.padrao === 'em_breve' ? x.estado : ('ligado' as const) }));
    expect(param(l, l[0]!).map((x) => x.id)).toEqual(['pix', 'sinal']);
    expect(funciona(l, l[2]!)).toBe(true);
    expect(funciona([{ ...l[0]!, estado: 'desligado' }, ...l.slice(1)], l[2]!)).toBe(false);
  });
  it('trocar o modo não leva sobra', () => {
    const t = { estado: 'teste' as const, cargos: ['Recepcao' as const], usuarios: ['a'], porcentagem: 25 };
    expect(usoDe('todos', t, 'eu')).toEqual({ estado: 'ligado', cargos: [], usuarios: [], porcentagem: 100 });
    expect(quemDe(usoDe('cargo', t, 'eu'))).toBe('cargo');
    expect(usoDe('teste', m('x'), 'eu')).toMatchObject({ usuarios: ['eu'], porcentagem: 0 });
  });
  it('fala quem usa', () => {
    const nome = (i: string): string => ({ a: 'Bia', b: 'Sofia' })[i] ?? '';
    expect(dizQuem({ estado: 'ligado', cargos: [], usuarios: [], porcentagem: 100 }, nome)).toBe('Todos');
    expect(dizQuem({ estado: 'teste', cargos: [], usuarios: ['a', 'b'], porcentagem: 0 }, nome)).toBe('Em teste, Bia e Sofia');
    expect(dizQuem({ estado: 'teste', cargos: [], usuarios: [], porcentagem: 100 }, nome)).toBe('Em teste, todos');
    expect(dizQuem({ estado: 'teste', cargos: [], usuarios: ['a'], porcentagem: 25 }, nome)).toBe('Em teste, Bia e 25% da equipe');
  });
  it('busca olha todos os grupos', () => {
    expect(filtra(v, 'agenda', 'tudo', 'TELE').map((x) => x.id)).toEqual(['tele']);
    expect(filtra(v, 'agenda', 'breve', '').map((x) => x.id)).toEqual(['tele']);
    expect(filtra(v, 'agenda', 'tudo', '')).toHaveLength(3);
  });
});
it('o que ainda não existe não aparece nem na janela de outro módulo', () => {
  const m = (id: string, x: Partial<Modulo> = {}): Modulo => ({ id, nome: id, texto: '', grupo: 'relacao', padrao: 'desligado', estado: 'desligado', depende: 'whatsapp', fora: null, ...x }) as Modulo;
  expect([m('hora_do_lembrete'), m('lembrete_remedio', { padrao: 'em_breve' }), m('entrada_unica'), m('hora_do_lembrete', { fora: 'ainda_nao' })].map(aparece)).toEqual([true, false, false, false]);
});
