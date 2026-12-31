import { describe, expect, it } from 'vitest';
import { telasDe, casa, pedido } from './frase';

describe('frase da busca', () => {
  it('separa o que fazer de quem é', () => {
    expect(pedido('marcar Nair')).toEqual({ verbo: 'marcar', nome: 'Nair' });
    expect(pedido('receita para a Nair Coelho')).toEqual({ verbo: 'receita', nome: 'Nair Coelho' });
    expect(pedido('  Nair Coelho ')).toEqual({ verbo: null, nome: 'Nair Coelho' });
    expect(pedido('Horário da Ângela')).toEqual({ verbo: 'marcar', nome: 'Ângela' });
    expect(pedido('receber da Nair')).toEqual({ verbo: 'receber', nome: 'Nair' });
    expect(pedido('cobrar Nair Coelho')).toEqual({ verbo: 'receber', nome: 'Nair Coelho' });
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

it('o nome exato da tela vem antes, e o assunto por último', () => {
  const t = [{ raiz: 'interno', nome: 'Recados' }, { raiz: 'servicos', nome: 'Serviços e preços' }, { raiz: 'equipe', nome: 'Equipe' }, { raiz: 'equipamentos', nome: 'Equipe de apoio' }];
  const q = (d: string) => { const r = telasDe(t, { interno: 'conversa equipe', servicos: 'tabela' }, d); return [r.exatas.map((x) => x.raiz), r.outras.map((x) => x.raiz)]; };
  expect(q('equipe')).toEqual([['equipe'], ['equipamentos', 'interno']]);
  expect(q('servicos e precos')).toEqual([['servicos'], []]);
  expect(q('abrir equipe')).toEqual([['equipe'], []]);
  expect(q('tabela')).toEqual([[], ['servicos']]);
  expect(q(' ')).toEqual([[], [...t.map((x) => x.raiz)]]);
});
