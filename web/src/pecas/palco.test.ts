import { describe, expect, it } from 'vitest';
import { palco } from './palco';

const janela = (nome: string, open: boolean, dentro: string[] = []): { nome: string; open: boolean; contains: (n: string) => boolean } => ({ nome, open, contains: (n) => dentro.includes(n) });

describe('onde o recado mora', () => {
  it('sem janela aberta, fica em casa', () => {
    expect(palco([], 'corpo')).toBeNull();
    expect(palco([janela('a', false)], 'corpo')).toBeNull();
  });
  it('vai para a janela aberta, senão o Desfazer não aceita toque', () => {
    expect(palco([janela('fechada', false), janela('carimbo', true)], 'corpo')?.nome).toBe('carimbo');
  });
  it('com duas, segue o foco mesmo que a de cima venha antes na página', () => {
    expect(palco([janela('cima', true, ['campo']), janela('baixo', true)], 'campo')?.nome).toBe('cima');
  });
  it('com uma dentro da outra, fica na de dentro', () => {
    expect(palco([janela('fora', true, ['campo']), janela('dentro', true, ['campo'])], 'campo')?.nome).toBe('dentro');
  });
  it('sem foco em nenhuma, fica na última', () => {
    expect(palco([janela('a', true), janela('b', true)], 'corpo')?.nome).toBe('b');
  });
});
