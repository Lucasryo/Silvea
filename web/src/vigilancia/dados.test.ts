import { describe, expect, it } from 'vitest';
import { type Aparelho, faltouVirgula, fora, grau, juntaPapel, numero, prazo, regua, ronda, tecla, type Turno } from './dados';

const digita = (t: string): string => [...t].reduce(tecla, '');
const vacina = { de: 2, ate: 8 };

describe('teclado da temperatura', () => {
  it('escreve uma casa e ignora o dedo a mais', () => {
    expect(digita('5,2')).toBe('5,2');
    expect(digita('5,27')).toBe('5,2');
    expect(digita('5,,2')).toBe('5,2');
    expect(digita(',4')).toBe('0,4');
    expect(digita('05')).toBe('5');
    expect(digita('1345')).toBe('134');
  });
  it('o menos liga e desliga em qualquer hora', () => {
    expect(digita('18-')).toBe('-18');
    expect(digita('-18-')).toBe('18');
    expect(numero('-')).toBeNull();
    expect(numero(digita('-0,5'))).toBe(-0.5);
    expect(tecla('-', 'apaga')).toBe('');
  });
  it('pergunta da vírgula só quando o número não faz sentido ali', () => {
    expect(faltouVirgula('52', vacina)).toBe('5,2');
    expect(faltouVirgula('12', vacina)).toBeNull();
    expect(faltouVirgula('99', vacina)).toBe('9,9');
    expect(faltouVirgula('5,2', vacina)).toBeNull();
    expect(faltouVirgula('52', null)).toBeNull();
    expect(faltouVirgula('134', { de: 121, ate: 135 })).toBeNull();
  });
});
describe('régua', () => {
  it('a ponta anda para caber o que saiu da faixa', () => {
    const r = regua(vacina, 30);
    expect(r.x(30)).toBeGreaterThan(90);
    expect(r.x(30)).toBeLessThanOrEqual(100);
    expect(r.x(2)).toBeLessThan(r.x(8));
    expect(fora(8, vacina)).toBe(false);
    expect(fora(8.1, vacina)).toBe(true);
  });
  it('número como gente escreve', () => {
    expect(grau(5.2)).toBe('5,2');
    expect(grau(-18)).toBe('\u221218');
  });
});
describe('ronda', () => {
  const a = (id: string, falta: boolean, turno: Turno = 'tarde'): Aparelho => ({ id, nome: id, onde: null, tipo: 'freezer', faixa: null, turnos: ['tarde'], todo_dia: false, calibrado_ate: null, revisado_ate: null, ativo: true, hoje: [{ turno, comecou: true, falta, leitura: null }], versao: 1 });
  it('começa no que a pessoa tocou e dá a volta', () => {
    const l = [a('1', true), a('2', false), a('3', true), a('4', true, 'manha')];
    expect(ronda(l, 'tarde', '3').map((x) => x.id)).toEqual(['3', '1']);
    expect(ronda(l, 'tarde', '2').map((x) => x.id)).toEqual(['2', '1', '3']);
    expect(ronda(l, 'tarde').map((x) => x.id)).toEqual(['1', '3']);
  });
});
it('prazo dito como se fala', () => {
  expect([-3, -1, 0, 1, 30].map(prazo)).toEqual(['Venceu há 3 dias', 'Venceu ontem', 'Vence hoje', 'Vence amanhã', 'Vence em 30 dias']);
});
it('papel mudado por duas pessoas junta: o digitado fica, o resto vem do servidor', () => {
  const antes = { tipo: 'alvara', nome: 'Alvará', numero: '10', onde: null, vence_em: '2027-01-10' } as const;
  const la = { ...antes, onde: 'Pasta azul', vence_em: '2028-01-10' };
  expect(juntaPapel({ ...antes, numero: '11', onde: '' }, antes, la)).toEqual({ f: { ...la, numero: '11' }, troca: [] });
  expect(juntaPapel({ ...antes, vence_em: '2029-01-10' }, antes, la)).toEqual({ f: { ...la, vence_em: '2029-01-10' }, troca: ['vence_em'] });
});
