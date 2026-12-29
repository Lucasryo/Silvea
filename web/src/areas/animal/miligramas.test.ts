import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { doNome, leMg, principios } from './miligramas';

const NOMES = readFileSync('../banco/catalogo/medicamentos.tsv', 'utf8').split('\n').map((l) => l.split('\t')[0]!);

it('no nome do remédio, o ponto de milhar entra inteiro', () => {
  expect(['Mesalazina 1.200 mg, liberação prolongada', 'Cefalexina 1.000 mg', 'Fosfomicina trometamol 5.631 mg, sachê', 'Azitromicina 500 mg', 'Prednisolona 2,5 mg'].map((n) => doNome(n, false))).toEqual(['1.200', '1.000', '5.631', '500', '2,5']);
  expect([doNome('Dipirona 500 mg/ml, gotas', true), doNome('Dipirona 500 mg/ml, gotas', false), doNome('Amoxicilina 250 mg/5 ml', true), doNome('Betaína 1.000 mg/g, sachê', false)]).toEqual(['500', '', '', '']);
});

const UM_SO = NOMES.filter((n) => !n.includes('+'));
const MISTOS = NOMES.filter((n) => n.includes('+'));
/** O número em mg de um pedaço do nome, lido por outro caminho: palavra por palavra. */
const espera = (n: string, un = 'mg'): number | undefined => {
  const p = n.replace(/,(?!\d)/g, '').split(' ');
  const i = p.indexOf(un);
  return i > 0 ? Number(p[i - 1]!.replace(/\./g, '').replace(',', '.')) : undefined;
};

it('todo nome do catálogo com um princípio só e ponto de milhar em mg vale o que está escrito', () => {
  const milhar = UM_SO.filter((n) => /\d\.\d{3} mg(?!\/)/.test(n) && (espera(n) ?? 0) >= 1000);
  expect(milhar.length).toBeGreaterThanOrEqual(25);
  // "Saccharomyces boulardii - 17 200 mg" se lê de dois jeitos: fica vazio, e a pessoa escreve.
  const vazios = UM_SO.filter((n) => espera(n) !== undefined && !doNome(n, false));
  expect(vazios).toEqual(UM_SO.filter((n) => n.startsWith('Saccharomyces') && n.includes('17 200 mg')));
  for (const n of UM_SO) if (espera(n) !== undefined && !vazios.includes(n)) expect([n, leMg(doNome(n, false))]).toEqual([n, espera(n)]);
});

it('remédio de um princípio só continua entrando preenchido, em comprimido e em líquido', () => {
  // Só um nome de um princípio traz dois números de força: o sachê "250 mg/1,25 g", que pergunta do lado seguro.
  expect(UM_SO.filter((n) => principios(n, false) ?? principios(n, true))).toEqual(UM_SO.filter((n) => n.startsWith('Saccharomyces boulardii 250 mg/1,25 g')));
  const liquidos = UM_SO.filter((n) => espera(n, 'mg/ml') !== undefined);
  expect(liquidos.length).toBeGreaterThan(300);
  for (const n of liquidos) expect([n, leMg(doNome(n, true))]).toEqual([n, espera(n, 'mg/ml')]);
});

it('todo nome do catálogo com mais de um princípio fica vazio e traz cada número com o seu nome', () => {
  const comprimidos = MISTOS.filter((n) => / mg \+/.test(n)), liquidos = MISTOS.filter((n) => n.includes(' mg/ml +'));
  expect([comprimidos.length, liquidos.length]).toEqual([88, 13]);
  for (const [lista, liquido] of [[comprimidos, false], [liquidos, true]] as const) for (const n of lista) {
    // Por outro caminho: os nomes antes do primeiro algarismo, os números entre os "+".
    const nomes = n.slice(0, n.search(/\d/)).trim().split(/ com | e /);
    const numeros = n.split('+').map((p) => espera(p.trim(), liquido ? 'mg/ml' : 'mg'));
    expect(numeros.length).toBe(nomes.length);
    expect([n, doNome(n, liquido)]).toEqual([n, '']);
    expect([n, principios(n, liquido)!.map((p) => [p.nome.toLowerCase(), leMg(p.mg)])]).toEqual([n, nomes.map((x, i) => [x.toLowerCase(), numeros[i]])]);
  }
  expect(comprimidos.filter((n) => principios(n, false)!.length === 3)).toHaveLength(4);
});

it('nome escrito à mão: cada número com o seu dono, e sem dono quando o texto não diz', () => {
  const le = (n: string, liquido = false): string[] | undefined => principios(n, liquido)?.map((p) => `${p.nome}|${p.mg}`);
  expect(le('Amoxicilina 500 mg + clavulanato 125 mg')).toEqual(['Amoxicilina|500', 'Clavulanato|125']);
  expect(le('amoxicilina + clavulanato 500 mg + 125 mg')).toEqual(['Amoxicilina|500', 'Clavulanato|125']);
  expect(le('Amoxicilina com clavulanato 500/125 mg')).toEqual(['Amoxicilina|500', 'Clavulanato|125']);
  expect(le('Amoxicilina com clavulanato 50 + 12,5 mg/ml', true)).toEqual(['Amoxicilina|50', 'Clavulanato|12,5']);
  expect(le('Fulano, beltrano e sicrano 1 mg + 2 mg + 3 mg')).toEqual(['Fulano|1', 'Beltrano|2', 'Sicrano|3']);
  // Marca, ou menos números que nomes: mostra o número e não inventa de quem é.
  expect(le('Marca Tal 875 mg + 125 mg')).toEqual(['|875', '|125']);
  expect(le('Amoxicilina com clavulanato 500 mg')).toEqual(['|500']);
  expect(le('Amoxicilina + clavulanato 500 mg')).toEqual(['|500']);
  // O outro número em outra unidade não vira miligrama.
  expect(le('Alendronato com colecalciferol 70 mg + 5.600 UI')).toEqual(['Alendronato|70']);
  expect([le('Ambroxol 15 mg/5ml, xarope', true), le('Azitromicina 500 mg')]).toEqual([undefined, undefined]);
});

it('nome escrito à mão com dois números de força pergunta, mesmo sem saber o dono de cada um', () => {
  const le = (n: string, liquido = false): string[] | undefined => principios(n, liquido)?.map((p) => `${p.nome}|${p.mg}`);
  expect(le('Amoxicilina/clavulanato 500 mg/125 mg')).toEqual(['|500', '|125']);
  expect(le('Sulfametoxazol/trimetoprima 400 mg/80 mg')).toEqual(['|400', '|80']);
  expect(le('Amoxicilina 500 mg e clavulanato 125 mg')).toEqual(['Amoxicilina|500', 'Clavulanato|125']);
  expect(le('Amoxicilina 500 mg com clavulanato 125 mg')).toEqual(['Amoxicilina|500', 'Clavulanato|125']);
  expect(le('Amoxicilina 500 mg, clavulanato 125 mg')).toEqual(['Amoxicilina|500', 'Clavulanato|125']);
  expect(le('Amoxicilina 50 mg/ml e clavulanato 12,5 mg/ml', true)).toEqual(['Amoxicilina|50', 'Clavulanato|12,5']);
  expect(['Amoxicilina/clavulanato 500 mg/125 mg', 'Amoxicilina 500 mg e clavulanato 125 mg'].map((n) => doNome(n, false))).toEqual(['', '']);
  expect(doNome('Amoxicilina 50 mg/ml e clavulanato 12,5 mg/ml', true)).toBe('');
  // Um número só, ou um número por quilo ou por mililitro, segue entrando preenchido.
  expect([doNome('Amoxicilina 250 mg/5 ml', false), doNome('Dipirona 500 mg/ml', true), doNome('Azitromicina 500 mg', false)]).toEqual(['', '500', '500']);
});

it('no campo de miligramas, 1.000 é mil, e o decimal continua decimal', () => {
  expect(['1.000', '1.200', '12.500', '1.250,5', '1000', '2,5', '2.5', '0.125', '0,125', ''].map(leMg)).toEqual([1000, 1200, 12500, 1250.5, 1000, 2.5, 2.5, 0.125, 0.125, null]);
  expect(leMg('mil')).toBeNaN();
});

it('número que pode ser lido de dois jeitos não entra sozinho', () => {
  expect([doNome('Mesalazina 1 200 mg', false), doNome('Mesalazina 1,2,3 mg', false), doNome('Mesalazina', false)]).toEqual(['', '', '']);
});
