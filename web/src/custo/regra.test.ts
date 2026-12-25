import { describe, expect, it } from 'vitest';
import { conta, diasQuePagam, fica, NADA, piso, semResposta, type Custo } from './regra';

const parte = (categoria: string, onde: 'casa' | 'atendimento' | 'fora', media: number, dito: number | null = null) => ({ categoria, onde, media, dito, versao: 0, de_fabrica: onde });
// 20 mil de casa, 40 mil que entram em 200 atendimentos de 30 minutos, e 25% do que entra vai embora.
const C: Custo = {
  meses: ['2026-10', '2026-11'], entrou: 4_000_000, taxas: 100_000, atendimentos: 200, atendidos_min: 6000, abertos_min: 9600, dias: 20, servicos: [],
  partes: [parte('aluguel', 'casa', 600_000), parte('equipe', 'casa', 999, 1_400_000), parte('contas_da_casa', 'casa', 0), parte('material', 'atendimento', 300_000), parte('repasses', 'atendimento', 600_000), parte('retiradas', 'fora', 900_000)],
};

describe('quanto custa abrir a porta', () => {
  it('hora, ponto em que a casa se paga e sobra', () => {
    const k = conta(C);
    expect(k).toMatchObject({ casa: 2_000_000, vai: 2500, hora: 20_000, horaAberta: 12_500, traz: 20_000, deixa: 15_000, precisa: 134, sobra: 1_000_000 });
    expect(diasQuePagam(k, C.dias)).toBe(14);
    expect(semResposta(C).map((p) => p.categoria)).toEqual(['contas_da_casa']);
  });
  it('o piso empata, e sobe até o real', () => {
    const k = conta(C);
    // 30 minutos custam 100 de sala; com 25% indo embora, empata em 133,34.
    expect(piso(k, 30)).toBe(13_400);
    expect(fica(k, 13_400, 30)).toBe(50);
    expect(fica(k, 10_000, 30)).toBe(-2500);
    expect(fica(k, piso(k, 50)! - 100, 50)!).toBeLessThanOrEqual(0);
  });
  it('a simulação mexe em uma coisa de cada vez', () => {
    expect(conta(C, { ...NADA, gasto: 300_000 })).toMatchObject({ casa: 2_300_000, precisa: 154, sobra: 700_000 });
    expect(conta(C, { ...NADA, atende: 100 })).toMatchObject({ atendimentos: 300, minutos: 9000, hora: 13_333, precisa: 134 });
    expect(conta(C, { ...NADA, preco: 10 })).toMatchObject({ traz: 22_000, deixa: 16_500, precisa: 122 });
    expect(conta(C, { ...NADA, atende: -80 }).sobra).toBe(-200_000);
    expect(diasQuePagam(conta(C, { ...NADA, atende: -80 }), 20)).toBeNull();
  });
  it('sem passado não inventa', () => {
    const k = conta({ ...C, entrou: 0, taxas: 0, atendimentos: 0, atendidos_min: 0, abertos_min: 0, dias: 0 });
    expect([k.hora, k.traz, k.precisa, piso(k, 30), fica(k, 100, 30), diasQuePagam(k, 0)]).toEqual([null, null, null, null, null, null]);
    // Tudo o que entra vai embora: nenhum número de atendimentos paga.
    expect(conta({ ...C, taxas: 9_000_000 })).toMatchObject({ vai: 10_000, precisa: null });
  });
});
