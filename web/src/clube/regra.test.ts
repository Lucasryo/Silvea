import { describe, expect, it } from 'vitest';
import { economia, frase, nivel, quantas, renova, sobra, tomDe, type Adesao, type Mensalidade, type Plano, type Saldo } from './regra';

const s = (vezes: number | null, usadas: number): Saldo => ({ procedimento_id: 'p', vezes, cada: 'mes', usadas, volta_em: '2027-01-10' });
const m = (situacao: Mensalidade['situacao'], vence_em: string): Mensalidade => ({ numero: 1, lancamento_id: 'l', valor: 18900, vence_em, situacao });

describe('plano da clínica', () => {
  it('a água da carteirinha sobe com o uso, e o que é sem limite não conta', () => {
    expect(nivel([s(4, 1), s(null, 9)])).toBe(0.25);
    expect(nivel([s(1, 3)])).toBe(1);
    expect(nivel([s(null, 2)])).toBe(0);
  });
  it('diz quanto sobra e quantas vezes cabem', () => {
    expect(sobra(s(2, 3))).toBe(0);
    expect(sobra(s(null, 3))).toBeNull();
    expect(quantas({ vezes: 1, cada: 'ano' })).toBe('1 por ano');
    expect(quantas({ vezes: null, cada: 'mes' })).toBe('sem limite');
  });
  it('separa mensalidade paga, vencida, futura e tirada', () => {
    const h = '2026-12-21';
    expect([m('confirmado', '2026-12-10'), m('previsto', '2026-12-10'), m('previsto', h), m('cancelado', h)].map((x) => tomDe(x, h))).toEqual(['pago', 'vencida', 'futura', 'fora']);
  });
  it('soma o que está combinado, e só fala em economia quando há', () => {
    expect(frase([{ por_mes: 18900 }, { por_mes: 39900 }] as Plano[])).toContain('588');
    expect(frase([])).toBe('Ninguém em um plano ainda');
    expect(economia({ preco: 18900, na_tabela: 43000 })).toBe(24100);
    expect(economia({ preco: 18900, na_tabela: 10000 })).toBeNull();
  });
  it('oferece renovar quando faltam menos de dois meses', () => {
    const a = { situacao: 'ativa', vai_ate: '2027-02-01' } as Adesao;
    expect(renova(a, '2026-12-21')).toBe(true);
    expect(renova({ ...a, vai_ate: '2027-06-01' }, '2026-12-21')).toBe(false);
  });
});
