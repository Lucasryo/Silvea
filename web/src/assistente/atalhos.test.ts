import { describe, expect, it } from 'vitest';
import { completa, nomeDe, prontos, semNome, temLacuna } from './atalhos';
import { FUNDOS, lugarDaHora, lugarDe } from './fundo';

describe('atalhos', () => {
  it('tira o nome de quem era, e só ele', () => {
    expect(semNome('marca o Lucas para sexta às 10h', 'Lucas Prado')).toBe('marca o ___ para sexta às 10h');
    expect(semNome('Atestado de 2 dias para Nair Coelho.', 'Nair Coelho')).toBe('Atestado de 2 dias para ___.');
    expect(semNome('marca Maria da Silva amanhã', 'Maria da Silva Reis')).toBe('marca ___ amanhã');
    expect(semNome('marca joão, com o Davi', 'João de Deus')).toBe('marca ___, com o Davi');
    expect(semNome('Quem falta confirmar?', 'Nair Coelho')).toBe('Quem falta confirmar?');
    expect(semNome('marca ela na sexta', 'Nair Coelho')).toBe('marca ela na sexta');
  });
  it('completa todos os pedidos com o mesmo valor', () => {
    const p = ['Marcar ___ na sexta', 'Atestado para ___'];
    expect(temLacuna(p)).toBe(true);
    expect(completa(p, ' Nair ')).toEqual(['Marcar Nair na sexta', 'Atestado para Nair']);
  });
  it('dá um nome curto', () => {
    expect(nomeDe('atestado de 2 dias para ___')).toBe('Atestado de 2 dias');
    expect(nomeDe('Quem falta confirmar amanhã?')).toBe('Quem falta confirmar amanhã');
    expect(nomeDe('___')).toBe('');
    expect(nomeDe('Me lembra de ligar para o laboratório às 15h').length).toBeLessThanOrEqual(32);
  });
  it('os da casa só têm o que a pessoa alcança', () => {
    expect(prontos(() => false)).toEqual([]);
    const l = prontos((x) => typeof x === 'string' && !/entrou|saiu|devendo/.test(x));
    expect(l.map((a) => a.nome)).toEqual(['Começo do dia', 'Fim do dia', 'Antes da consulta', 'Dúvida de remédio']);
    expect(l[1]!.passos).toHaveLength(2);
    const at = (a?: 'dias' | 'texto') => prontos((x) => typeof x !== 'string' && x.faz === 'atestado', a).map((x) => x.passos[0]);
    expect([at(), at('texto')]).toEqual([['Atestado de 2 dias para ___'], ['Atestado para ___']]);
  });
});
describe('fundo', () => {
  it('acompanha a hora, e cada um tem o seu lugar', () => {
    expect([60, 420, 620, 900, 1100, 1300].map(lugarDaHora)).toEqual(['serra', 'mar', 'luz', 'lago', 'nuvem', 'serra']);
    expect(lugarDe('liso', 600)).toBeNull();
    expect(FUNDOS.filter((x) => x.v !== 'liso').every((x) => lugarDe(x.v, 600))).toBe(true);
  });
});
