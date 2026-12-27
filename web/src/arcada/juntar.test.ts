import { expect, it } from 'vitest';
import type { PassoArcada } from '../nucleo/tipos';
import { diferencas, junta, type Boquinha } from './juntar';

const p = (id: string, n: number, k: PassoArcada['k']): PassoArcada => ({ id, n, k });
const base: Boquinha = { dentes: { 36: { f: { O: 'carie' } }, 11: { nota: 'Sensível' } }, plano: [p('a', 36, 'rest')] };

it('soma o que cada tela marcou, também no mesmo dente', () => {
  const aqui: Boquinha = { dentes: { 36: { f: { O: 'carie', D: 'carie' } }, 11: { nota: 'Sensível' } }, plano: base.plano };
  const la: Boquinha = { dentes: { 36: { f: { O: 'rest' } }, 11: { nota: 'Sensível' }, 46: { falta: 1 } }, plano: [p('b', 46, 'impl')] };
  expect(junta(base, aqui, la)).toEqual({ dentes: { 36: { f: { O: 'rest', D: 'carie' } }, 11: { nota: 'Sensível' }, 46: { falta: 1 } }, plano: [p('b', 46, 'impl')] });
  expect(diferencas(base, aqui, la)).toEqual([
    { n: 36, aqui: 'cárie oclusal e distal, plano: restauração', la: 'restaurado, oclusal', choca: false },
    { n: 46, aqui: 'nada marcado', la: 'ausente, plano: implante', choca: false },
  ]);
});
it('mudaram a mesma marca: diz que choca, e fica a daqui', () => {
  const aqui: Boquinha = { dentes: { ...base.dentes, 11: { nota: 'Quebrou' } }, plano: base.plano };
  const la: Boquinha = { dentes: { ...base.dentes, 11: { nota: 'Trincou' } }, plano: base.plano };
  expect(diferencas(base, aqui, la)).toEqual([{ n: 11, aqui: 'nada marcado, nota "Quebrou"', la: 'nada marcado, nota "Trincou"', choca: true }]);
  expect(junta(base, aqui, la).dentes[11]).toEqual({ nota: 'Quebrou' });
});
it('o que uma tela tirou sai, e sem a boca comum nada se perde', () => {
  const aqui: Boquinha = { dentes: { 11: { nota: 'Sensível' } }, plano: [] };
  const la: Boquinha = { dentes: { ...base.dentes, 21: { coroa: 1 } }, plano: base.plano };
  expect(junta(base, aqui, la)).toEqual({ dentes: { 11: { nota: 'Sensível' }, 21: { coroa: 1 } }, plano: [] });
  expect(junta(null, aqui, la)).toEqual(la);
});
it('o mesmo caminho escolhido nas duas telas não é diferença', () => {
  const uma = { dentes: {}, plano: [p('a', 36, 'canal')] }, outra = { dentes: {}, plano: [p('b', 36, 'canal')] };
  expect(diferencas({ dentes: {}, plano: [] }, uma, outra)).toEqual([]);
});
