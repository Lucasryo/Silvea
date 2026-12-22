import { describe, expect, it } from 'vitest';
import { cpf, faz, novos, semTitulos, telefone, type Marco } from './diz';

const m = (id: string, tipo: Marco['tipo'], quem: string | null, quando: string): Marco => ({ id, tipo, quem, quando, texto: '', situacao: '' });
describe('ficha do paciente', () => {
  it('tira os títulos do resumo', () => expect(semTitulos('Queixa\nDor de cabeça.\n\nConduta\nRepouso.')).toBe('Dor de cabeça. Repouso.'));
  it('marca só o que os outros fizeram depois da minha última vez', () => {
    const l = [m('d', 'atendimento', 'Dra. Marina', '2026-12-21T10:00'), m('c', 'receita', 'Dr. Davi', '2026-11-20T10:00'), m('b', 'atendimento', 'Dra. Marina', '2026-09-17T10:00'), m('a', 'atendimento', 'Dr. Davi', '2026-01-02T10:00')];
    const n = novos(l, 'Dra. Marina', '2026-12-21', (q) => q.slice(0, 10));
    expect(n.ultima?.id).toBe('b');
    expect([...n.ids]).toEqual(['c']);
    expect(novos(l, 'Enf. Paula', '2026-12-21', (q) => q.slice(0, 10)).ids.size).toBe(0);
  });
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
