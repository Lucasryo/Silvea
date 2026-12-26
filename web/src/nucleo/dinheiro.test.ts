import { describe, expect, it } from 'vitest';
import { cento, comSinal, divide, leCento, leReais, noCampo, parteDe, procura, reais, TETO } from './dinheiro';

/** O navegador separa `R$` com espaço que não quebra. */
const limpo = (t: string): string => t.replace(/\u00a0/g, ' ');

describe('dinheiro', () => {
  it('lê do jeito que se digita aqui', () => {
    for (const [t, v] of [['80', 8000], ['80,5', 8050], ['80,50', 8050], ['1.234,56', 123456], ['1.234', 123400], ['R$ 1.200.000', 120_000_000], ['80.50', 8050], [' 7 , 05 ', 705], ['80,', 8000]] as const) expect(leReais(t), t).toBe(v);
  });
  it('não adivinha o que não entendeu', () => {
    for (const t of ['', 'oi', '1,234,5', '12.34.5', '1.2345', '-80', '8,555', ',50', '100.000.001']) expect(leReais(t), t).toBeNull();
    expect(leReais('100.000.000')).toBe(TETO);
  });
  it('volta para o campo sem perder centavo', () => {
    for (const v of [0, 5, 8000, 8050, 123456, 99_999_999]) expect(leReais(noCampo(v))).toBe(v);
    expect(noCampo(null)).toBe('');
  });
  it('mostra o sinal e esconde zeros à toa', () => {
    expect(limpo(reais(123400))).toBe('R$ 1.234');
    expect(limpo(reais(8050))).toBe('R$ 80,50');
    expect(limpo(comSinal(-6000))).toBe('\u2212 R$ 60');
    expect(limpo(comSinal(6000))).toBe('+ R$ 60');
  });
  it('porcentagem em centésimos, de ida e volta', () => {
    expect(cento(4050)).toBe('40,5%');
    expect(leCento('40,5')).toBe(4050);
    expect(leCento('100%')).toBe(10_000);
    for (const t of ['', '101', '-1', 'x', '1,234']) expect(leCento(t), t).toBeNull();
  });
  it('faz a conta do servidor: meio centavo sobe e as parcelas somam o total', () => {
    expect(parteDe(105, 5000)).toBe(53);
    expect(parteDe(TETO, 9999)).toBe(9_999_000_000);
    expect(divide(1000, 3)).toEqual([334, 333, 333]);
    expect(divide(2, 5).reduce((a, b) => a + b)).toBe(2);
  });
});

describe('busca com valor', () => {
  const acha = (b: string, v: number, t = 'Bruno Lacerda Consulta Pix'): boolean => procura(b)(t, v);
  it('com os centavos, só o valor exato', () => {
    for (const b of ['R$ 1,00', 'r$1,00', '1,00', 'bruno R$ 1,00', '1,00 pix']) expect(acha(b, 100), b).toBe(true);
    for (const v of [10_100, 110_000, 150]) expect(acha('R$ 1,00', v)).toBe(false);
    expect(acha('1.234,50', 123_450)).toBe(true);
  });
  it('sem os centavos, serve o pedaço, com ponto ou sem', () => {
    for (const b of ['R$ 1', '1234', '1.234', 'R$ 1.234', '']) expect(acha(b, 123_400), b).toBe(true);
    expect(acha('1,', 100), 'no meio da digitação a lista não some').toBe(true);
    expect(acha('lacerda bruno', 100)).toBe(true);
    expect(acha('nair', 100)).toBe(false);
  });
});
