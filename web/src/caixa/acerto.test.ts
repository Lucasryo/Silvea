import { describe, expect, it } from 'vitest';
import { confereAcerto, pedidoDoAcerto, valores, type Parte } from './acerto';
import { deUma, vezes } from './taxas';

const l = { valor: 34_790, tipo: 'entrada' as const, versao: 2, forma: 'credito' as const, taxa: 0 };
const p = (forma: Parte['forma'], valor: number | null = null, taxa: number | null = null): Parte => ({ forma, valor, taxa });

describe('corrigir um recebimento', () => {
  it('põe a taxa que ficou de fora no balcão', () => {
    expect(confereAcerto([p('credito')], l, 'Faltou a taxa')).toBe('Mude a forma ou a taxa.');
    expect(confereAcerto([p('credito', null, 1110)], l, 'oi')).toContain('motivo');
    expect(confereAcerto([p('credito', null, 34_791)], l, 'Faltou a taxa')).toBe('A taxa passou do valor.');
    expect(confereAcerto([p('credito', null, 1110)], l, 'Faltou a taxa')).toBe('');
    expect(pedidoDoAcerto([p('credito', null, 1110)], l, ' Faltou a taxa ')).toEqual({ rota: 'forma', corpo: { versao: 2, forma: 'credito', taxa: 1110, motivo: 'Faltou a taxa' } });
  });
  it('divide em formas sem errar a soma, e Pix não leva taxa', () => {
    const v = [p('pix', 20_000, 500), p('debito', null, 300)];
    expect(valores(v, l.valor)).toEqual([20_000, 14_790]);
    expect(pedidoDoAcerto(v, l, 'Pagou em duas formas')).toEqual({
      rota: 'dividir',
      corpo: { versao: 2, motivo: 'Pagou em duas formas', partes: [{ forma: 'pix', valor: 20_000, taxa: 0 }, { forma: 'debito', valor: 14_790, taxa: 300 }] },
    });
    expect(confereAcerto([p('pix'), p('debito')], l, 'Duas formas')).toContain('quanto');
    expect(confereAcerto([p('pix', 34_790), p('debito')], l, 'Duas formas')).toContain('valor inteiro');
    expect(confereAcerto([p('pix', 100), p(null)], l, 'Duas formas')).toBe('Escolha a forma.');
  });
});

it('a combinada de uma vez só é a que vale sem ninguém dizer', () => {
  const v = [{ forma: 'credito', de: 2, ate: 6, taxa: 450 }, { forma: 'credito', de: 1, ate: 1, taxa: 319 }];
  expect([deUma(v, 'credito')?.taxa, deUma(v, 'debito')]).toEqual([319, undefined]);
  expect(v.map(vezes)).toEqual(['2 a 6 vezes', 'À vista']);
});
