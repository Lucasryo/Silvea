import { expect, it } from 'vitest';
import { naBarra } from './barra';

const TRES = ['Dra. Marina', 'Dr. Davi', 'Enf. Paula'];

it('no notebook, a semana de três pessoas mostra tudo numa linha', () => {
  expect(naBarra(1162, 'semana', TRES)).toEqual({ nomes: true, linha: true });
  expect(naBarra(1162, 'dia', TRES)).toEqual({ nomes: true, linha: true });
});
it('com mais gente do que cabe, os nomes viram lista em vez de sair cortados', () => {
  expect(naBarra(1162, 'semana', [...TRES, 'Dra. Fernanda', 'Dr. Augusto'])).toEqual({ nomes: false, linha: true });
});
it('na tela estreita, o Quem ligou vai para Mais', () => {
  expect(naBarra(976, 'semana', TRES)).toEqual({ nomes: false, linha: false });
  expect(naBarra(976, 'dia', TRES)).toEqual({ nomes: true, linha: false });
});
it('quem atende sozinho não perde nada', () => expect(naBarra(976, 'semana', ['Inara'])).toEqual({ nomes: true, linha: true }));
it('antes de medir, não esconde nada', () => expect(naBarra(0, 'semana', TRES)).toEqual({ nomes: true, linha: true }));
