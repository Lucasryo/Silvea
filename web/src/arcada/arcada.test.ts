import { describe, expect, it } from 'vitest';
import type { Procedimento } from '../nucleo/tipos';
import { faceEm } from './cena';
import { aplica, bocaDe, caminhos, doPlano, enxuga, novoPasso, precisa, preco, resumo, tomDe, visitas } from './dados';
import { entende, junta, sobra } from './ditado';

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
    expect(entende('quarenta e seis cárie oclusal e distal, 36 ausente').achados.map((x) => [x.n, x.e, x.f])).toEqual([[46, 'carie', ['O', 'D']], [36, 'falta', []]]);
    expect(entende('dois um quebrado').achados[0]).toMatchObject({ n: 21, e: 'trinca' });
  });
  const li = (t: string): [number, string, string][] => entende(t).achados.map((x) => [x.n, x.e, x.f.join('')]);
  const nao = (t: string): string[] => entende(t).naoLidos.map((x) => x.texto);
  it('sem cárie não é cárie, e só tira a cárie que havia', () => {
    expect(li('17 sem cárie')).toEqual([[17, 'sem_carie', '']]);
    expect(li('o 17 não tem cárie')).toEqual([[17, 'sem_carie', '']]);
    expect(li('17 hígido')).toEqual([[17, 'ok', '']]);
    expect(junta({ 17: { coroa: 1, f: { O: 'carie', D: 'rest' } } }, entende('17 sem cárie').achados)).toEqual({ 17: { coroa: 1, f: { D: 'rest' } } });
  });
  it('a face não dita é pergunta, nunca palpite', () => {
    const x = entende('36 está com cárie').achados[0]!;
    expect([x.f, x.falta]).toEqual([[], true]);
    expect(junta({}, [x])).toEqual({});
    expect(entende('36 com cárie do lado lingual').achados[0]!.f).toEqual(['L']);
  });
  it('número que não é dente não empresta nada ao vizinho', () => {
    expect(li('36 canal feito, 49 quebrado')).toEqual([[36, 'canal', '']]);
    expect(nao('36 canal feito, 49 quebrado')).toEqual(['49 quebrado']);
    expect(li('36 canal feito e 49 quebrado')).toEqual([[36, 'canal', '']]);
    expect(nao('36 ausente, 90, cárie distal')).toEqual(['90', 'cárie distal']);
    expect(entende('55 cárie oclusal').naoLidos[0]!.porque).toContain('dente de leite');
    expect(li('46 ausente há 2 meses')).toEqual([[46, 'falta', '']]);
    expect(entende('140 reais e 99').achados).toEqual([]);
  });
  it('o mesmo dente pode ter mais de uma coisa, cada uma com a sua face', () => {
    expect(li('36 canal feito e quebrado')).toEqual([[36, 'canal', ''], [36, 'trinca', '']]);
    expect(li('46 cárie distal e restauração oclusal')).toEqual([[46, 'carie', 'D'], [46, 'rest', 'O']]);
    expect(li('46 cárie oclusal, distal, canal feito')).toEqual([[46, 'carie', 'OD'], [46, 'canal', '']]);
    expect(li('46 oclusal com cárie')).toEqual([[46, 'carie', 'O']]);
  });
  it('com o número no fim, a frase é dele', () => {
    expect(li('cárie oclusal no 46, ausente o 36')).toEqual([[46, 'carie', 'O'], [36, 'falta', '']]);
    expect(li('cárie no 46 e quebrado o 36')).toEqual([]);
    expect(nao('cárie no 46 e quebrado o 36')).toHaveLength(1);
  });
  it('o que não entendeu, mostra', () => {
    expect(nao('46 e 47 cárie oclusal')).toEqual(['46 e']);
    expect(nao('36 cárie distal com mobilidade')).toEqual(['36: mobilidade']);
    expect(li('36 precisa de canal')).toEqual([]);
    expect(entende('36 precisa de canal').naoLidos[0]!.porque).toContain('caminho');
    expect(li('36 ausente com cárie')).toEqual([]);
    expect(nao('gengiva sangrando')).toEqual(['gengiva sangrando']);
  });
  it('junta sem apagar a nota nem a outra face', () => {
    expect(junta({ 46: { nota: 'x', f: { O: 'rest' } } }, entende('46 cárie distal').achados)).toEqual({ 46: { nota: 'x', f: { O: 'rest', D: 'carie' } } });
    expect(junta({ 46: { nota: 'x', trinca: 1 } }, entende('46 ausente').achados)).toEqual({ 46: { nota: 'x', falta: 1 } });
  });
});

it('o que não foi entendido sobra para continuar escrito', () => {
  expect(sobra(entende('46 cárie oclusal, 99 cárie'))).toContain('99');
  expect(sobra(entende('46 cárie oclusal'))).toBe('');
});
