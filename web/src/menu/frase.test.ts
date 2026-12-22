import { describe, expect, it } from 'vitest';
import { casa, pedido } from './frase';

describe('frase da busca', () => {
  it('separa o que fazer de quem é', () => {
    expect(pedido('marcar Nair')).toEqual({ verbo: 'marcar', nome: 'Nair' });
    expect(pedido('receita para a Nair Coelho')).toEqual({ verbo: 'receita', nome: 'Nair Coelho' });
    expect(pedido('  Nair Coelho ')).toEqual({ verbo: null, nome: 'Nair Coelho' });
    expect(pedido('Horário da Ângela')).toEqual({ verbo: 'marcar', nome: 'Ângela' });
  });
  it('só o verbo não procura ninguém', () => {
    expect(pedido('marcar')).toEqual({ verbo: 'marcar', nome: '' });
  });
  it('acha por começo de palavra, sem acento e fora de ordem', () => {
    expect(casa('Horários e feriados', 'feri')).toBe(true);
    expect(casa('Histórico', 'histo')).toBe(true);
    expect(casa('Quem pode o quê', 'pode quem')).toBe(true);
    expect(casa('Estoque', 'toque')).toBe(false);
  });
});
