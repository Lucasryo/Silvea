import { expect, it } from 'vitest';
import { diferenca, escreve, leNumero } from './numero';

it('lê vírgula, ponto e milhar', () => {
  expect(['72,4', '72.4', ' 72 ', '1.250,5', '-6', ',5', '72,'].map(leNumero)).toEqual([72.4, 72.4, 72, 1250.5, -6, 0.5, 72]);
});
it('vazio não é zero, e letra não vira número', () => {
  expect(leNumero('  ')).toBe(null);
  expect(leNumero('7a')).toBeNaN();
  expect(leNumero('1,2,3')).toBeNaN();
});
it('escreve sem zero sobrando, e diz a diferença', () => {
  expect([escreve(72), escreve(72.4), escreve(null), escreve(0)]).toEqual(['72', '72,4', '', '0']);
  expect([diferenca(70.2, 71), diferenca(71, 70.2), diferenca(71, 71.01)]).toEqual(['-0,8', '+0,8', '']);
});
