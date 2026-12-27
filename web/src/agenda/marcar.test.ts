import { describe, expect, it } from 'vitest';
import { quemPrimeiro, servicoAgora } from './marcar';

describe('o serviço de quem está marcando', () => {
  const base = { quer: undefined, dele: ['exame'], clinica: 9, aberto: true };
  it('pelo botão de marcar, não vem com serviço que ninguém escolheu', () => {
    expect(servicoAgora(base)).toBe('');
    expect(servicoAgora({ ...base, dele: ['consulta', 'retorno'] })).toBe('');
  });
  it('clínica de um serviço só já vem com ele', () => expect(servicoAgora({ ...base, dele: ['sessao'], clinica: 1 })).toBe('sessao'));
  it('tocar na coluna de alguém continua trazendo o primeiro serviço dela, se são poucos', () => {
    expect(servicoAgora({ ...base, dele: ['consulta', 'retorno'], aberto: false })).toBe('consulta');
    expect(servicoAgora({ ...base, dele: ['a', 'b', 'c', 'd', 'e', 'f', 'g'], aberto: false })).toBe('');
  });
  it('quem já teve a primeira conversa vem com a sessão ao tocar na coluna, e com nada pelo botão', () => {
    const volta = { ...base, dele: ['primeira', 'sessao'], saida: 'sessao' };
    expect(servicoAgora({ ...volta, aberto: false })).toBe('sessao');
    expect(servicoAgora(volta)).toBe('');
    expect(servicoAgora({ ...volta, aberto: false, quer: 'primeira' })).toBe('primeira');
  });
  it('o escolhido vale, e some quando a pessoa não faz', () => {
    expect(servicoAgora({ ...base, quer: 'consulta', dele: ['exame', 'consulta'] })).toBe('consulta');
    expect(servicoAgora({ ...base, quer: 'consulta' })).toBe('');
  });
});

describe('com quem fica o serviço escolhido', () => {
  it('quem faz e tem a primeira hora livre', () => expect(quemPrimeiro([{ id: 'marina', livre: 600 }, { id: 'davi', livre: 540 }])).toBe('davi'));
  it('empate segue a ordem da clínica, e dia cheio não deixa sem ninguém', () => {
    expect(quemPrimeiro([{ id: 'marina', livre: 540 }, { id: 'davi', livre: 540 }])).toBe('marina');
    expect(quemPrimeiro([{ id: 'marina', livre: null }, { id: 'davi', livre: null }])).toBe('marina');
    expect(quemPrimeiro([{ id: 'marina', livre: null }, { id: 'davi', livre: 900 }])).toBe('davi');
    expect(quemPrimeiro([])).toBeUndefined();
  });
});
