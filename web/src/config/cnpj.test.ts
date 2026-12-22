import { describe, expect, it } from 'vitest';
import { cnpjBonito, cnpjVale } from './cnpj';

describe('cnpj', () => {
  it('põe a pontuação enquanto se escreve', () => {
    expect(cnpjBonito('11222')).toBe('11.222');
    expect(cnpjBonito('11222333000181')).toBe('11.222.333/0001-81');
  });
  it('confere os dígitos do antigo e do novo, com letras', () => {
    expect(cnpjVale('11.222.333/0001-81')).toBe(true);
    expect(cnpjVale('11.222.333/0001-82')).toBe(false);
    expect(cnpjVale('12.ABC.345/01DE-35')).toBe(true);
    expect(cnpjVale('11.111.111/1111-11')).toBe(false);
    expect(cnpjVale('11222')).toBe(false);
  });
});
