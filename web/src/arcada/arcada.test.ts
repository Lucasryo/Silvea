import { describe, expect, it } from 'vitest';
import type { Procedimento } from '../nucleo/tipos';
import { faceEm } from './cena';
import { aplica, bocaDe, caminhos, doPlano, enxuga, novoPasso, precisa, preco, resumo, tomDe, visitas } from './dados';
import { entende, junta } from './ditado';

const tabela = (l: Record<string, number>): Procedimento[] => Object.entries(l).map(([nome, preco], i) => ({ id: String(i), nome, preco, versao: 1 }));

describe('caminhos', () => {
  it('siso ausente e falta já resolvida não pedem nada', () => {
    expect(precisa(18, { falta: 1 })).toBe(false);
    expect(precisa(36, { falta: 1 })).toBe(true);
    expect(precisa(36, { falta: 1, impl: 1 })).toBe(false);
  });
  it('não diz que o vizinho é inteiro: diz que não há nada anotado', () => {
    expect(caminhos(36, { falta: 1 })[0]!.porque).toContain('sem nada anotado');
    expect(caminhos(36, { falta: 1 }, { 37: { coroa: 1 } })[0]!.porque).toContain('O 37 tem coroa');
  });
  it('sem vizinho não oferece ponte', () => {
    expect(caminhos(36, { falta: 1 }, { 37: { falta: 1 } }).map((c) => c.k)).toEqual(['impl', 'espera']);
  });
  it('nervo atingido vem antes da cárie, e muita cárie pede coroa', () => {
    expect(caminhos(46, { polpa: 1, f: { O: 'carie' } })[0]!.k).toBe('canal');
    expect(caminhos(46, { f: { O: 'carie', M: 'carie', D: 'carie' } })[0]!.k).toBe('coroa');
    expect(caminhos(46, { f: { O: 'rest' } })).toEqual([]);
  });
});

describe('preço e visitas', () => {
  it('vale o preço inteiro; sem ele, a soma das etapas; sem as duas, não inventa', () => {
    const etapas = { Implante: 240000, 'Coroa do implante': 165000 };
    expect(preco({ k: 'impl' }, tabela(etapas)).total).toBe(405000);
    expect(preco({ k: 'impl' }, tabela({ ...etapas, 'implante e coroa': 390000 })).total).toBe(390000);
    expect(preco({ k: 'impl' }, tabela({ Implante: 1 })).total).toBeNull();
    expect(preco({ k: 'rest' }, null).total).toBeNull();
    expect(preco({ k: 'espera' }, null).total).toBe(0);
  });
  it('visita vazia some e o que ficou de fora não entra', () => {
    const v = visitas([{ id: 1, n: 46, k: 'rest', visita: 1 }, { id: 2, n: 36, k: 'impl', visita: 2 }, { id: 3, n: 21, k: 'rest', fora: true }], tabela({ Restauração: 33000 }));
    expect(v.map((x) => x.it.map((i) => i.nome))).toEqual([['Restauração'], ['Implante'], ['Coroa do implante']]);
    expect(v[0]!.val).toBe(33000);
    expect(v.reduce((s, x) => s + x.semPreco, 0)).toBe(1);
  });
  it('mudou o dente, o caminho que não serve sai; extração pedida à mão fica', () => {
    const p = [novoPasso('a', 46, 'rest'), novoPasso('b', 11, 'extr')];
    expect(doPlano({ 46: { f: { O: 'carie' } } }, p)).toHaveLength(2);
    expect(doPlano({ 46: { falta: 1 }, 11: {} }, p).map((x) => x.n)).toEqual([11]);
  });
});

describe('boca', () => {
  it('a ponte cobre os vizinhos sem mexer na boca de hoje', () => {
    const d = { 36: { falta: 1 as const }, 35: { f: { O: 'carie' as const } } };
    const b = bocaDe(d);
    aplica(b, 36, 'ponte', 0);
    expect(b[35]!.coroa).toBe(0);
    aplica(b, 36, 'ponte', 1);
    expect([b[35]!.coroa, b[36]!.ponte, b[37]!.coroa]).toEqual([2, true, 2]);
    expect(d[35].f.O).toBe('carie');
    expect(tomDe(36, b[36]!)).toBe('novo');
  });
  it('resume e enxuga', () => {
    expect(resumo(46, { f: { O: 'carie', D: 'carie' } })).toBe('cárie oclusal e distal');
    expect(resumo(11, { f: { O: 'rest' } })).toBe('restaurado, incisal');
    expect(enxuga({ 11: { f: {}, nota: ' ' }, 12: { trinca: true } })).toEqual({ 12: { trinca: 1 } });
  });
  it('o toque marca a face que está embaixo do dedo', () => {
    expect(faceEm(46, [0, 0, 0.1])).toBe('O');
    expect(faceEm(46, [0.9, 0.1, 0.5])).toBe('M');
    expect(faceEm(46, [0, 0, 1.4])).toBeNull();
  });
});

describe('ditado', () => {
  it('lê número falado e escrito, com faces', () => {
    expect(entende('quarenta e seis cárie oclusal e distal, 36 ausente').map((x) => [x.n, x.e, x.f])).toEqual([[46, 'carie', ['O', 'D']], [36, 'falta', []]]);
    expect(entende('dois um quebrado')[0]).toMatchObject({ n: 21, e: 'trinca' });
  });
  it('sem cárie não é cárie, e face não dita pede conferência', () => {
    expect(entende('17 sem cárie')[0]!.e).toBe('ok');
    expect(entende('17 cárie')[0]!.certeza).toBe('média');
    expect(entende('140 reais e 99')).toEqual([]);
  });
  it('junta sem apagar a nota nem a outra face', () => {
    expect(junta({ 46: { nota: 'x', f: { O: 'rest' } } }, entende('46 cárie distal'))).toEqual({ 46: { nota: 'x', f: { O: 'rest', D: 'carie' } } });
    expect(junta({ 46: { nota: 'x', trinca: 1 } }, entende('46 ausente'))).toEqual({ 46: { nota: 'x', falta: 1 } });
  });
});
