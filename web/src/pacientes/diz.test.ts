import { describe, expect, it } from 'vitest';
import { cpf, disca, faz, semTitulos, separaFone, telefone, telefoneCerto } from './diz';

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
    expect(telefone('+55 11 90000-0004')).toBe('(11) 90000-0004');
    expect(telefone('5511900000004')).toBe('(11) 90000-0004');
    expect(telefone('011900000004')).toBe('(11) 90000-0004');
    expect(telefone('+351 910 000 004')).toBe('+351 910 000 004');
    expect(disca('+351 910 000 004')).toBe('+351910000004');
    expect(cpf('52998224725')).toBe('529.982.247-25');
    expect(cpf('5299')).toBe('529.9');
  });
  // Os mesmos exemplos de `telefone_se_le_de_um_jeito_so`, no servidor.
  it('o zero e o 55 da frente saem, e nenhum outro número some', () => {
    for (const t of ['(21) 98877-6655', '021 98877-6655', '0 21 98877 6655', '+55 21 98877-6655', '+55 (021) 98877-6655', '5521988776655', '55 021 98877-6655'])
      expect(telefone(t), t).toBe('(21) 98877-6655');
    for (const [t, c] of [['(55) 99999-1234', '(55) 99999-1234'], ['055 3222-1234', '(55) 3222-1234'], ['55 99 3521-1234', '(99) 3521-1234'], ['(21) 98877-66551', '(21) 98877-66551'], ['(55) 99999-12345', '(55) 99999-12345'], ['0800 123 4567', '0800 123 4567']] as const)
      expect(telefone(t), t).toBe(c);
    for (const t of ['(21) 98877-66551', '(55) 99999-12345', '(21) 98877-6655 / 3322-1100', '21 8877-66']) expect(telefoneCerto(t), t).toBe(false);
    // Algarismo por algarismo, como no teclado, dá no mesmo.
    for (const t of ['021988776655', '+5521988776655', '5599981234567', '055999991234']) {
      let v = '';
      for (const c of t) v = telefone(v + c);
      expect(v, t).toBe(telefone(t));
    }
    expect([disca('021 98877-6655'), disca('(21) 98877-6655 recado Tonha 3322-1100'), disca('+55 21 98877-6655')]).toEqual(['21988776655', '21988776655', '+5521988776655']);
  });
  it('o segundo telefone e o recado ficam à vista', () => {
    for (const [t, um, resto] of [['21 98877-6655 / recado Tonha 3322-1100', '21 98877-6655', '/ recado Tonha 3322-1100'], ['(21) 98877-6655 3322-1100', '(21) 98877-6655', '3322-1100'], ['21 3322-1100 ou 21 98877-6655', '21 3322-1100', 'ou 21 98877-6655'], ['11 9000 0000 4', '11 9000 0000 4', ''], ['(21) 9887', '(21) 9887', '']] as const)
      expect(separaFone(t), t).toEqual({ um, resto });
    let v = '';
    for (const c of '21988776655 / recado Tonha 3322-1100') v = telefone(v + c);
    expect(v).toBe('(21) 98877-6655 / recado Tonha 3322-1100');
  });
  it.each(['(11) 90000-0004', '1130000004', '011900000004', '+55 11 90000-0004', '+351 910 000 004'])('dá para discar %s', (t) => expect(telefoneCerto(t)).toBe(true));
  it.each(['', '12', '90000-0004', '(20) 90000-0004', '(11) 80000-00041', '(11) 1000-0004', '+12'])('não dá para discar "%s"', (t) => expect(telefoneCerto(t)).toBe(false));
});
