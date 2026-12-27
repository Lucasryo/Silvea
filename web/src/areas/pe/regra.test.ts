import { expect, it } from 'vitest';
import { faixa, ladosDe, lugar, numera, raioDe, voltou, type Achado } from './regra';

const a = (id: string, m: Partial<Achado> = {}): Achado => ({ id, paciente_id: 'p', atendimento_id: null, lado: 'direito', vista: 'planta', x: 0.5, y: 0.9, tipo: 'calo', tamanho_mm: null, nota: null, situacao: 'aberto', quando: '2026-10-01T10:00:00Z', resolvido_em: null, por: null, pode_mudar: true, versao: 1, ...m });

it('diz a parte do pé, e a sola é vista por baixo', () => {
  expect([lugar(a('1')), lugar(a('2', { x: 0.2, y: 0.3 })), lugar(a('3', { lado: 'esquerdo', x: 0.8, y: 0.3 })), lugar(a('4', { vista: 'dorso', x: 0.27, y: 0.1 })), lugar(a('5', { lado: 'esquerdo', vista: 'dorso', x: 0.72, y: 0.12 })), lugar(a('6', { x: 0.18, y: 0.2 })), lugar(a('7', { vista: 'dorso', y: 0.5 }))])
    .toEqual(['no calcanhar', 'embaixo do dedinho', 'embaixo do dedinho', 'no dedão', 'no dedão', 'no dedinho', 'em cima do pé']);
});
it('o meio da sola é o meio da sola, e a borda de fora é só a faixa de fora', () => {
  const em = (x: number, lado: 'direito' | 'esquerdo'): string => lugar(a('1', { x, y: 0.6, lado }));
  expect([0.5, 0.42, 0.75, 0.2].map((x) => em(x, 'direito'))).toEqual(['no meio da sola', 'no meio da sola', 'no arco', 'na borda de fora']);
  expect([0.5, 0.42, 0.25, 0.8].map((x) => em(x, 'esquerdo'))).toEqual(['no meio da sola', 'no meio da sola', 'no arco', 'na borda de fora']);
});
it('na sola o pé direito fica à esquerda de quem olha, e de cima não', () => {
  expect([ladosDe('planta')[0], ladosDe('dorso')[0]]).toEqual(['direito', 'esquerdo']);
});
it('o número é o da ordem em que apareceu, e os abertos vêm antes', () => {
  const l = [a('novo', { quando: '2026-12-01T10:00:00Z' }), a('velho', { situacao: 'resolvido', resolvido_em: '2026-11-01T10:00:00Z' })];
  expect(numera(l).map((x) => [x.a.id, x.n])).toEqual([['novo', 2], ['velho', 1]]);
});
it('a faixa vai do dia em que apareceu até sarar, ou até agora', () => {
  const de = Date.parse('2026-10-01T10:00:00Z'), agora = Date.parse('2026-10-11T10:00:00Z');
  expect(faixa(a('1'), de, agora)).toEqual({ x: 0, w: 1 });
  expect(faixa(a('1', { quando: '2026-10-03T10:00:00Z', resolvido_em: '2026-10-08T10:00:00Z' }), de, agora)).toEqual({ x: 0.2, w: 0.5 });
});
it('reconhece o que voltou no mesmo lugar', () => {
  const antes = a('1', { situacao: 'resolvido', resolvido_em: '2026-11-01T10:00:00Z' }), agora = a('2', { quando: '2026-12-01T10:00:00Z', x: 0.55 });
  expect(voltou(agora, [antes, agora])?.id).toBe('1');
  expect(voltou(a('3', { quando: '2026-12-01T10:00:00Z', x: 0.1, y: 0.3 }), [antes])).toBeUndefined();
  expect(voltou(antes, [antes, agora])).toBeUndefined();
});
it('a marca tem o tamanho de verdade, sem sumir nem tomar o pé', () => {
  expect([raioDe(null), raioDe(20), raioDe(300)]).toEqual([5, 18.400000000000002, 60]);
});
