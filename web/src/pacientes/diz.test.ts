import { describe, expect, it } from 'vitest';
import { cpf, faz, semTitulos, telefone } from './diz';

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
    expect(cpf('52998224725')).toBe('529.982.247-25');
    expect(cpf('5299')).toBe('529.9');
  });
});
