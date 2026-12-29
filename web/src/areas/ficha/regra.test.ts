import { describe, expect, it } from 'vitest';
import type { AreaId, Avaliacao, Campo, Ficha } from '../tipos';
import { anterior, celulas, daProfissao, erroDe, fichasDe, pontosDe, resumo, textosDe, valoresDe } from './regra';

const campo = (id: string, m: Partial<Campo> = {}): Campo => ({ id, nome: id, curto: id, tipo: 'numero', unidade: 'cm', min: 1, max: 200, casas: 1, opcoes: [], ajuda: null, ...m });
const f: Ficha = {
  id: 'x', area: 'fisioterapia', nome: 'Medidas', texto: '', linhas: [],
  partes: [{ nome: 'A', campos: [campo('peso', { nome: 'Peso', unidade: 'kg' }), campo('flexao', { nome: 'Flexão', tipo: 'lado', unidade: '°', casas: 0 }), campo('p1', { nome: 'Sono', tipo: 'escolha', unidade: null, min: null, max: null, opcoes: [{ v: '0', t: 'Nenhuma vez' }, { v: '1', t: 'Vários dias' }] })] }],
  contas: [{ id: 'imc', nome: 'IMC', unidade: 'kg/m²', casas: 1, formula: 'Peso pela altura ao quadrado', fonte: 'OMS' }],
};
const av = (quando: string, valores: Avaliacao['valores']): Avaliacao => ({ id: quando, ficha: 'x', quando, por: '', valores, contas: {}, faltou: {}, nota: null, atendimento_id: null, versao: 1 });

it('campo de dois lados ocupa duas células, na ordem da ficha', () => {
  expect(celulas(f).map((c) => c.k)).toEqual(['peso', 'flexao.d', 'flexao.e', 'p1']);
});
it('só o que está certo vira valor, e a vírgula vale', () => {
  expect(valoresDe(f, { peso: '72,4', 'flexao.d': '120', 'flexao.e': '999', p1: '1' })).toEqual({ peso: 72.4, flexao: { d: 120 }, p1: '1' });
  expect(valoresDe(f, { peso: ' ', 'flexao.d': 'x' })).toEqual({});
});
it('diz o limite que passou', () => {
  const c = f.partes[0]!.campos[0]!;
  expect([erroDe(c, '300'), erroDe(c, '0'), erroDe(c, 'a'), erroDe(c, ''), erroDe(c, '72')]).toEqual(['O maior é 200 kg', 'O menor é 1 kg', 'Só número', '', '']);
});
it('altura em metros vira centímetros, e só ela', () => {
  const h = campo('altura', { nome: 'Altura', min: 30, max: 260 }), g: Ficha = { ...f, partes: [{ nome: 'A', campos: [h, campo('cintura', { min: 20 })] }] };
  for (const [t, cm] of [['1,72', 172], ['1.72', 172], ['1,7', 170], ['1,725', 172.5], ['0,52', 52], ['172', 172], ['172,5', 172.5]] as const) {
    expect(erroDe(h, t), t).toBe('');
    expect(valoresDe(g, { altura: t }), t).toEqual({ altura: cm });
  }
  expect([erroDe(h, '1'), erroDe(h, '2'), erroDe(h, '2,8'), erroDe(h, '300')]).toEqual(['Em centímetros, como 172', 'Em centímetros, como 172', 'Em centímetros, como 172', 'O maior é 260 cm']);
  expect(valoresDe(g, { cintura: '1,72' })).toEqual({});
});
it('o que guardou volta igual para o campo', () => {
  const v = { peso: 1072.45, flexao: { d: -6, e: 0 }, p1: '0' };
  expect(textosDe(f, v)).toEqual({ peso: '1072,45', 'flexao.d': '-6', 'flexao.e': '0', p1: '0' });
});
it('compara com a última vez que aquela célula foi medida', () => {
  const l = [av('2026-12-01', { peso: 70 }), av('2026-11-01', { peso: 71, flexao: { d: 100 } })];
  expect(anterior(l, celulas(f)[0]!)?.v).toBe(70);
  expect(anterior(l, celulas(f)[1]!)).toEqual({ v: 100, quando: '2026-11-01' });
  expect(anterior(l, celulas(f)[3]!)).toBe(null);
  expect(pontosDe(l, celulas(f)[0]!).map((p) => p.v)).toEqual([71, 70]);
});
it('o resumo diz a fórmula ao lado da conta', () => {
  expect(resumo(f, { peso: 72.4, flexao: { d: 120, e: 138 }, p1: '1' }, { contas: { imc: 26.59 }, faltou: {} })).toBe('Medidas: peso 72,4 kg; flexão direito 120° e esquerdo 138°; sono vários dias; IMC 26,6 kg/m² (Peso pela altura ao quadrado).');
  expect(resumo(f, {}, { contas: {}, faltou: {} })).toBe('');
});

describe('as fichas de quem atende', () => {
  const ficha = (id: string, ...areas: AreaId[]) => ({ id, area: areas[0]!, areas }) as unknown as Ficha;
  const todas = [ficha('medidas', 'nutricao', 'medica'), ficha('sinais', 'veterinaria'), ficha('humor', 'psicologia', 'medica'), ficha('pele', 'estetica', 'medica')];
  const ids = (m: AreaId | null, o: AreaId[]) => fichasDe(todas, m, o).map((x) => x.id);
  it('começa pela área da pessoa e segue com as da casa', () => {
    expect(ids('veterinaria', ['veterinaria'])).toEqual(['sinais']);
    expect(ids('estetica', ['psicologia', 'estetica'])).toEqual(['pele', 'humor']);
    expect(ids('medica', ['medica'])).toEqual(['medidas', 'humor', 'pele']);
  });
  it('na janela, quem atende escolhe entre as da própria profissão, e a pedida abre sempre', () => {
    const l = fichasDe(todas, 'estetica', ['psicologia', 'estetica']);
    expect(daProfissao(l, ['estetica'], '').map((x) => x.id)).toEqual(['pele']);
    expect(daProfissao(l, ['estetica'], 'humor').map((x) => x.id)).toEqual(['pele', 'humor']);
    expect(daProfissao(l, ['odonto'], '')).toHaveLength(2);
  });
  it('sem área escolhida, ou sem ficha da área, mostra todas', () => {
    expect(ids(null, [])).toHaveLength(4);
    expect(ids('odonto', ['odonto'])).toHaveLength(4);
  });
});

it('campo de dois lados com opções guarda a opção como veio, e lê pelo nome', () => {
  const forca = campo('forca', { nome: 'Força', tipo: 'lado', unidade: null, min: null, max: null, opcoes: [{ v: 0, t: '0, sem contração' }, { v: 5, t: '5, força completa' }] });
  const g = { ...f, linhas: [], contas: [], partes: [{ nome: 'M', campos: [forca] }] } as Ficha;
  expect(erroDe(forca, '5')).toBe('');
  expect(valoresDe(g, { 'forca.d': '5', 'forca.e': '0' })).toEqual({ forca: { d: 5, e: 0 } });
  expect(textosDe(g, { forca: { d: 5, e: 0 } })).toEqual({ 'forca.d': '5', 'forca.e': '0' });
  expect(resumo(g, { forca: { d: 5, e: 0 } }, { contas: {}, faltou: {} })).toContain('força: direito 5, força completa e esquerdo 0, sem contração');
});
it('no meio da frase só a primeira letra da opção desce, e a sigla não', () => {
  const op = (k: string, ...t: string[]): Campo => campo(k, { nome: k, tipo: 'escolha', unidade: null, min: null, max: null, opcoes: t.map((x, i) => ({ v: String(i), t: x })) });
  const g = { ...f, linhas: [], contas: [], partes: [{ nome: 'M', campos: [op('Fototipo', 'III, bronzeia aos poucos'), op('Refluxo', 'V, raramente'), op('Base', 'DUM pela última menstruação'), op('Pele', 'Oleosa no Nariz'), campo('queixa', { nome: 'Queixa', tipo: 'texto', unidade: null })] }] } as Ficha;
  expect(resumo(g, { Fototipo: '0', Refluxo: '0', Base: '0', Pele: '0', queixa: 'Manchas na testa.' }, { contas: {}, faltou: {} })).toBe('Medidas: fototipo III, bronzeia aos poucos; refluxo V, raramente; base DUM pela última menstruação; pele oleosa no Nariz; queixa Manchas na testa.');
});
