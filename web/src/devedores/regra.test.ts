import { describe, expect, it } from 'vitest';
import { reais } from '../nucleo/dinheiro';
import { atraso, aVencer, divide, mensagem, oDito, type Deve } from './regra';

const d = (x: Partial<Deve>): Deve => ({ paciente_id: 'p', nome: 'Rui Teles', telefone: '11990000000', soma: 18_000, dias: 3, passo: 'falar', hoje: false, contas: [{ id: '1', versao: 1, descricao: 'Sessão', valor: 18_000, vence_em: '2026-12-18', parcela: null, parcelas: null }], ditos: [], ...x });

describe('quem deve', () => {
  it('sem nada vencido, diz quanto ainda vai vencer', () => {
    expect(aVencer({ contas: 1, pessoas: 1, soma: 32_000 })).toBe(`Ainda vai vencer ${reais(32_000)}, de 1 pessoa`);
    expect(aVencer({ contas: 3, pessoas: 2, soma: 90_000 })).toBe(`Ainda vão vencer ${reais(90_000)}, de 2 pessoas`);
    expect(aVencer({ contas: 0, pessoas: 0, soma: 0 })).toBe('');
  });
  it('o tom muda com o tempo e nunca aperta', () => {
    const v = [d({}), d({ dias: 20 }), d({ dias: 90 }), d({ passo: 'voltar', ditos: [{ id: 'x', como: 'prometeu', texto: null, promete: '2026-12-20', dia: '2026-12-10', por: 'Nico' }] })].map((x) => mensagem(x, 'Clínica Ipê'));
    expect(v[0]).toContain('passou despercebido');
    expect(v[1]).toContain('melhor dia');
    expect(v[2]).toContain('dividir');
    expect(v[3]).toContain('combinado para 20/12');
    for (const m of v) {
      expect(m).toMatch(/^Oi, Rui! Aqui é da Clínica Ipê\./);
      expect(m).toContain('Se já pagou');
      // Nem ameaça, nem cadastro de devedor, nem corte de atendimento.
      expect(m).not.toMatch(/dívida|devedor|inadimpl|negativ|protest|judicial|SPC|Serasa|suspen|cancel|urgente|última/i);
    }
  });
  it('mais de uma conta fica no plural', () => {
    const x = d({}).contas[0]!;
    for (const dias of [3, 20, 90]) expect(mensagem(d({ dias, contas: [x, { ...x, id: '2' }] }), 'Clínica Ipê')).toMatch(/ficaram em aberto 2/i);
    expect(mensagem(d({}), 'Clínica Ipê')).toContain('ficou em aberto');
  });
  it('parcelas, atraso e frase da conversa', () => {
    expect(divide(10_000, 3)).toEqual([3334, 3333, 3333]);
    expect([divide(500, 0), divide(500, 99).length]).toEqual([[500], 24]);
    expect([atraso(1), atraso(12), atraso(95)]).toEqual(['desde ontem', 'há 12 dias', 'há 3 meses']);
    expect(oDito({ id: 'x', como: 'prometeu', texto: 'recebe dia 5', promete: '2027-01-06', dia: '2026-12-21', por: 'Nico' })).toBe('Prometeu para 06/01: recebe dia 5');
  });
});
