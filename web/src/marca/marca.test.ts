import { expect, test } from 'vitest';
import { contraste } from '../nucleo/cor';
import { cnpjBonito, conserta, corDe, suaveDe } from './logo';

test('a suave nasce da cor e deixa ler; cor clara demais ganha uma irmã que passa', () => {
  for (const c of ['#0F6478', '#566218', '#7A2E8E', '#B4232A']) {
    expect(contraste(c, suaveDe(c))).toBeGreaterThanOrEqual(4.5);
    expect(conserta(c)).toBeNull();
  }
  for (const c of ['#F9B52B', '#7FD1AE', '#FF8A00', '#FFFFFF']) {
    const n = conserta(c)!;
    expect(contraste(n, '#FFFFFF')).toBeGreaterThanOrEqual(4.5);
    expect(contraste(n, suaveDe(n))).toBeGreaterThanOrEqual(4.5);
  }
});
test('a cor da logo ignora branco, preto e transparente', () => {
  const px = (n: number, c: number[]): number[] => Array.from({ length: n }, () => c).flat();
  expect(corDe(new Uint8ClampedArray([...px(500, [255, 255, 255, 255]), ...px(300, [20, 20, 20, 255]), ...px(80, [15, 100, 120, 255]), ...px(900, [200, 0, 0, 0])]))).toBe('#0F6478');
  expect(corDe(new Uint8ClampedArray(px(400, [128, 128, 128, 255])))).toBeNull();
});
test('CNPJ se arruma enquanto digita, com letra também', () => {
  expect(cnpjBonito('12345')).toBe('12.345');
  expect(cnpjBonito('12abc34501de35')).toBe('12.ABC.345/01DE-35');
});
