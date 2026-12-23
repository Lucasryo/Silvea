import { expect, it } from 'vitest';
import { caminho, leValor, type Meta } from './meta';

const m = (x: Partial<Meta>): Meta => ({ id: 'a', tratamento_id: 't', nome: '', comeco: null, alvo: 0, agora: null, unidade: null, situacao: 'andando', chegou: false, passos: [], versao: 1, ...x });
it('anda para cima e para baixo', () => {
  expect(caminho(m({ comeco: 60, alvo: 120, agora: 90 }))).toBe(0.5);
  expect(caminho(m({ comeco: 8, alvo: 2, agora: 5 }))).toBe(0.5);
  expect(caminho(m({ comeco: 8, alvo: 2, agora: 9 }))).toBe(0);
  expect(caminho(m({ alvo: 120 }))).toBe(0);
});
it('meta de palavras usa quanto do caminho a pessoa disse', () => {
  const passo = { id: 'p', quando: '', valor: 6, agora: 'sobe com apoio', nota: null, por: '', atendimento_id: null };
  expect(caminho(m({ alvo: 'subir escada', passos: [passo] }))).toBe(0.6);
  expect([leValor('12,5'), leValor(' subir escada '), leValor('')]).toEqual([12.5, 'subir escada', null]);
});
