import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { doNome, leMg } from './miligramas';

const NOMES = readFileSync('../banco/catalogo/medicamentos.tsv', 'utf8').split('\n').map((l) => l.split('\t')[0]!);

it('no nome do remédio, o ponto de milhar entra inteiro', () => {
  expect(['Mesalazina 1.200 mg, liberação prolongada', 'Cefalexina 1.000 mg', 'Fosfomicina trometamol 5.631 mg, sachê', 'Azitromicina 500 mg', 'Prednisolona 2,5 mg'].map((n) => doNome(n, false))).toEqual(['1.200', '1.000', '5.631', '500', '2,5']);
  expect([doNome('Dipirona 500 mg/ml, gotas', true), doNome('Dipirona 500 mg/ml, gotas', false), doNome('Amoxicilina 250 mg/5 ml', true), doNome('Betaína 1.000 mg/g, sachê', false)]).toEqual(['500', '', '', '']);
});

it('todo nome do catálogo com ponto de milhar em mg vale o que está escrito', () => {
  // O primeiro número em mg do nome, lido por outro caminho: palavra por palavra.
  const espera = (n: string): number | undefined => {
    const p = n.replace(/,(?!\d)/g, '').split(' ');
    const i = p.indexOf('mg');
    return i > 0 ? Number(p[i - 1]!.replace(/\./g, '').replace(',', '.')) : undefined;
  };
  const primeiro = NOMES.filter((n) => /\d\.\d{3} mg(?!\/)/.test(n) && (espera(n) ?? 0) >= 1000);
  expect(primeiro.length).toBeGreaterThanOrEqual(37);
  // "Saccharomyces boulardii - 17 200 mg" se lê de dois jeitos: fica vazio, e a pessoa escreve.
  const vazios = NOMES.filter((n) => espera(n) !== undefined && !doNome(n, false));
  expect(vazios).toEqual(NOMES.filter((n) => n.startsWith('Saccharomyces') && n.includes('17 200 mg')));
  for (const n of NOMES) if (espera(n) !== undefined && !vazios.includes(n)) expect([n, leMg(doNome(n, false))]).toEqual([n, espera(n)]);
});

it('no campo de miligramas, 1.000 é mil, e o decimal continua decimal', () => {
  expect(['1.000', '1.200', '12.500', '1.250,5', '1000', '2,5', '2.5', '0.125', '0,125', ''].map(leMg)).toEqual([1000, 1200, 12500, 1250.5, 1000, 2.5, 2.5, 0.125, 0.125, null]);
  expect(leMg('mil')).toBeNaN();
});

it('número que pode ser lido de dois jeitos não entra sozinho', () => {
  expect([doNome('Mesalazina 1 200 mg', false), doNome('Mesalazina 1,2,3 mg', false), doNome('Mesalazina', false)]).toEqual(['', '', '']);
});
