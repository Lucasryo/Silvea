import { expect, it } from 'vitest';
import { emPalavras, lePessoa, lugar, traco, type Mapa } from './regra';

it('uma linha vira uma pessoa no mapa', () => {
  expect(lePessoa('mãe Rosa, próxima')).toEqual({ nome: 'Rosa', papel: 'mãe', geracao: -1, idade: null, falecida: false, tipo: 'proximo' });
  expect(lePessoa('irmão Caio, não se falam')).toMatchObject({ nome: 'Caio', geracao: 0, tipo: 'rompido' });
  expect(lePessoa('avó, falecida')).toMatchObject({ nome: 'Avó', geracao: -2, falecida: true });
  expect(lePessoa('marido Ivan')).toMatchObject({ nome: 'Ivan', tipo: 'casal' });
  expect(lePessoa('Turma do trabalho, distante')).toMatchObject({ nome: 'Turma do trabalho', papel: null, geracao: 0, tipo: 'distante' });
  expect(lePessoa('ex-marido Ivo, 44 anos')).toMatchObject({ nome: 'Ivo', idade: 44, tipo: 'separado' });
  expect(lePessoa('terapeuta de antes Célia')).toMatchObject({ nome: 'Célia', papel: 'terapeuta de antes' });
  expect(lePessoa('amiga do trabalho, próxima')).toMatchObject({ nome: 'Amiga do trabalho', papel: 'amiga' });
  expect(lePessoa('irmã da Rita')).toMatchObject({ nome: 'Irmã da Rita', papel: 'irmã' });
  expect(lePessoa('  ')).toBeNull();
});
it('cada pessoa ganha um lugar livre', () => {
  const m: Mapa = { pessoas: [], lacos: [] };
  for (let i = 0; i < 7; i++) m.pessoas.push({ id: String(i), nome: '', papel: null, geracao: -1, idade: null, falecida: false, ...lugar(m, -1) });
  expect(new Set(m.pessoas.map((p) => `${p.x.toFixed(2)}/${p.y.toFixed(2)}`)).size).toBe(7);
});
it('ninguém nasce em cima do laço de outra pessoa', () => {
  const m: Mapa = { pessoas: [{ id: 'eu', nome: '', papel: null, geracao: 0, idade: null, falecida: false, x: 0.5, y: 0.5 }], lacos: [] };
  for (const g of [-1, -1, 0, 1, 1, 0, 0, 0]) m.pessoas.push({ id: String(m.pessoas.length), nome: '', papel: null, geracao: g, idade: null, falecida: false, ...lugar(m, g) });
  const fora = m.pessoas.slice(1).map((p) => Math.atan2(p.y - 0.5, (p.x - 0.5) * 1.4));
  for (const [i, a] of fora.entries()) for (const b of fora.slice(i + 1)) expect(Math.abs(a - b)).toBeGreaterThan(0.2);
});
it('o laço some quando as pessoas se encostam e se lê em palavras', () => {
  expect(traco('casal', { x: 0, y: 0 }, { x: 10, y: 0 }, 20)).toBe('');
  expect(traco('conflito', { x: 0, y: 0 }, { x: 200, y: 0 }, 20)).toMatch(/^M23\.0 0\.0L/);
  expect(emPalavras({ pessoas: [{ id: 'a', nome: 'Rosa', papel: 'mãe', geracao: -1, idade: 60, falecida: false, x: 0, y: 0 }], lacos: [{ de: 'a', para: 'eu', tipo: 'cuida', nota: null }] }, 'Clara')).toEqual(['Rosa cuida de Clara']);
});
