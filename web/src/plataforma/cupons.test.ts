import { describe, expect, it } from 'vitest';
import { conta } from './dados';
import { com, estado, noAr, quanto, usos } from './cupons';

const pc = (por_cento: number, meses: number): { por_cento: number; valor: null; meses: number } => ({ por_cento, valor: null, meses });

describe('cupons no painel', () => {
  it('diz o desconto e por quanto tempo', () => {
    expect(quanto(pc(20, 3))).toBe('20% a menos por 3 meses');
    expect(quanto({ por_cento: null, valor: 5_000, meses: 1 }).replace(/\s/g, ' ')).toBe('R$ 50 a menos no primeiro mês');
  });
  it('faz a conta do servidor, e não promete o que o cartão não cobra', () => {
    expect(com(19_999, pc(15, 3))).toBe(19_999 - 3_000);
    expect(com(5_000, { por_cento: null, valor: 4_950, meses: 3 })).toBe(50);
    expect(com(5_000, { por_cento: null, valor: 4_951, meses: 3 })).toBeNull();
    expect(com(5_000, { por_cento: null, valor: 0, meses: 3 })).toBeNull();
  });
  it('separa quem digitou de quem pagou', () => {
    expect(usos({ digitaram: 0, assinaram: 0, usos_ate: null })).toBe('Ninguém ainda');
    expect(usos({ digitaram: 3, assinaram: 2, usos_ate: 10 })).toBe('2 assinaram, 1 ainda não, de 10');
  });
  it('cada estado tem o seu nome', () => {
    expect(estado({ estado: 'vale', vale_ate: null }).t).toBe('Valendo');
    expect(noAr({ estado: 'sem_cupom', de: null, ate: null, cupom: 'VERAO' }).t).toContain('VERAO');
  });
  it('a auditoria conta em português', () => {
    const f = (acao: string, detalhe: object): string => conta({ id: '1', quando: '2026-12-21T10:00:00Z', quem: 'Equipe', clinica: null, acao, detalhe } as never, []);
    expect(f('criou_cupom', { codigo: 'VERAO', por_cento: 20, valor: null, meses: 3 })).toBe('criou o cupom VERAO, 20% a menos por 3 meses');
    expect(f('mudou_cupom', { codigo: 'VERAO', faz: 'parou' })).toBe('parou o cupom VERAO');
    expect(f('mudou_banner', { lugar: 'faixa', ligado: true, titulo: 'Volta às aulas' })).toBe('pôs no site a faixa: Volta às aulas');
    expect(f('mudou_banner', { lugar: 'entrada', ligado: false, titulo: '' })).toBe('desligou a janela de entrada do site');
    for (const a of ['digitou_cupom', 'acabou_desconto']) expect(f(a, { codigo: 'VERAO', onde: 'plano', valor: 19_900, de: 15_000, para: 19_900 })).not.toMatch(/_|undefined|\[object/);
  });
});
