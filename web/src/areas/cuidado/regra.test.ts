import { describe, expect, it } from 'vitest';
import { falta, novoItem, PRAZOS, prazoDe, PRONTOS, quando, VEZES, vezDe } from './regra';

describe('prescrição de cuidado', () => {
  it('escreve quando e até quando, como no papel', () => {
    expect(quando(novoItem({ vezes: 2, dias: 7 }))).toBe('2 vezes por dia, por 7 dias.');
    expect(quando(novoItem({ se_precisar: true, continuo: true }))).toBe('Quando precisar, até conversarmos de novo.');
    expect(quando(novoItem())).toBe('');
  });
  it('a escolha volta igual ao que foi escolhido', () => {
    for (const v of VEZES) expect(vezDe(novoItem(v.faz))).toBe(v.v);
    for (const p of PRAZOS) expect(prazoDe(novoItem(p.faz))).toBe(p.v);
  });
  it('os prontos já estão completos e nenhum tem dose', () => {
    for (const p of PRONTOS) {
      const i = novoItem(p);
      expect(falta(i)).toBe('');
      expect(`${i.nome} ${i.instrucao}`).not.toMatch(/\d ?(mg|ml|gotas?|comprimidos?)\b/i);
    }
    expect(falta(novoItem({ nome: 'Diário' }))).toBe('dizer como fazer');
  });
});
