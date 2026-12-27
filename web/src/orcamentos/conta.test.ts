import { describe, expect, it } from 'vitest';
import { batiza, soma } from './conta';

describe('conta do orçamento', () => {
  const itens = [{ preco: 12000, quantidade: 10 }, { preco: 3333, quantidade: 1 }];
  it('desconto em porcentagem arredonda como o servidor', () => {
    expect(soma(itens, { tipo: 'cento', v: 1000 })).toEqual({ total: 123333, desconto: 12333, pagar: 111000, passou: 0 });
    expect(soma(itens, { tipo: 'cento', v: 0 }).pagar).toBe(123333);
  });
  it('desconto maior que o total diz em quanto passou', () => {
    expect(soma(itens, { tipo: 'valor', v: 999_999 })).toEqual({ total: 123333, desconto: 123333, pagar: 0, passou: 876_666 });
    expect(soma([], { tipo: 'cento', v: 1000 })).toEqual({ total: 0, desconto: 0, pagar: 0, passou: 0 });
  });
  it('dá nome ao que foi montado', () => {
    const x = (descricao: string, quantidade = 1): { descricao: string; quantidade: number } => ({ descricao, quantidade });
    expect(batiza([])).toBe('');
    expect(batiza([x('Fisioterapia, 1 sessão', 10)])).toBe('Fisioterapia, 10 sessões');
    expect(batiza([x('Curativo', 3)])).toBe('Curativo, 3 vezes');
    expect(batiza([x('Consulta'), x('Curativo')])).toBe('Consulta e Curativo');
    expect(batiza([x('Consulta'), x('Curativo'), x('Retorno')])).toBe('Consulta e mais 2');
    expect(batiza([x('a'.repeat(200))]).length).toBe(160);
  });
});
