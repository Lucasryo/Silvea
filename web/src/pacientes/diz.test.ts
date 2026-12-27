import { describe, expect, it } from 'vitest';
import { cpf, disca, faz, semTitulos, telefone, telefoneCerto } from './diz';

describe('ficha do paciente', () => {
  it('tira os títulos do resumo', () => expect(semTitulos('Queixa\nDor de cabeça.\n\nConduta\nRepouso.')).toBe('Dor de cabeça. Repouso.'));
  it('fala o tempo que passou', () => {
    expect(faz('2026-12-20', '2026-12-21')).toBe('ontem');
    expect(faz('2026-11-20', '2026-12-21')).toBe('há 1 mês');
    expect(faz('2025-10-20', '2026-12-21')).toBe('há 1 ano');
  });
  it('arruma telefone e CPF enquanto digita', () => {
    expect(telefone('11900000004')).toBe('(11) 90000-0004');
    expect(telefone('1130000004')).toBe('(11) 3000-0004');
    expect(telefone('119')).toBe('(11) 9');
    expect(telefone('+55 11 90000-0004')).toBe('+55 11 90000-0004');
    expect(telefone('5511900000004')).toBe('(11) 90000-0004');
    expect(telefone('011900000004')).toBe('(11) 90000-0004');
    expect(telefone('+351 910 000 004')).toBe('+351 910 000 004');
    expect(disca('+351 910 000 004')).toBe('+351910000004');
    expect(cpf('52998224725')).toBe('529.982.247-25');
    expect(cpf('5299')).toBe('529.9');
  });
  it.each(['(11) 90000-0004', '1130000004', '011900000004', '+55 11 90000-0004', '+351 910 000 004'])('dá para discar %s', (t) => expect(telefoneCerto(t)).toBe(true));
  it.each(['', '12', '90000-0004', '(20) 90000-0004', '(11) 80000-00041', '(11) 1000-0004', '+12'])('não dá para discar "%s"', (t) => expect(telefoneCerto(t)).toBe(false));
});
