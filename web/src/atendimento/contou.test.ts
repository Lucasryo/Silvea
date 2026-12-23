import { describe, expect, it } from 'vitest';
import type { Contada } from '../nucleo/tipos';
import { emFrase, porQueVeio } from './contou';

const c = (id: string, resposta: string, valor: Contada['valor'] = resposta, pergunta = 'E isto?'): Contada => ({ id, pergunta, resposta, valor });
describe('o que a pessoa contou antes de chegar', () => {
  it('sem pergunta da profissão, vai o motivo e o que ela contou, como sempre', () => {
    expect(emFrase({ respostas: { motivo: 'Retorno', conta: 'Melhorei bem' }, perguntas: [] })).toBe('Retorno. Melhorei bem');
    expect(emFrase({ respostas: { motivo: 'Retorno' } })).toBe('Retorno');
  });
  it('na veterinária vira uma história curta', () => {
    const perguntas = [c('notou', 'Manca da pata de trás.\nChora quando pula'), c('desde', 'Há alguns dias', 'dias'), c('come', 'Menos que o normal', 'menos'), c('fezes', 'Normais', 'normais'), c('vomito', 'Não', 'nao'), c('peso', '5,2 kg', 5.2)];
    expect(emFrase({ respostas: { motivo: null }, perguntas })).toBe('Manca da pata de trás. Chora quando pula. Começou há alguns dias. Come menos que o normal. Fezes: normais. Não vomitou. Peso dito pelo tutor: 5,2 kg.');
    expect(porQueVeio({ respostas: { motivo: null }, perguntas })).toContain('Manca');
  });
  it('a mesma pergunta em duas profissões não se confunde, e o contato fica fora do texto', () => {
    expect(emFrase({ respostas: {}, perguntas: [c('ja_fez', 'Sim', true), c('emergencia', 'Minha irmã')] })).toBe('Já fez terapia antes.');
    expect(emFrase({ respostas: {}, perguntas: [c('ja_fez', 'Limpeza de pele em março')] })).toBe('Já fez: Limpeza de pele em março.');
  });
  it('um copo é um copo, zero de dor é dito e sigla não perde a letra grande', () => {
    expect(emFrase({ respostas: {}, perguntas: [c('agua', '1 copos', 1), c('dor', '0 de 10', 0), c('medicamentos', 'AAS')] })).toBe('Bebe 1 copo de água por dia. Dor 0 de 10 quando respondeu. Usa: AAS.');
  });
  it('pergunta nova do servidor não some', () => {
    expect(emFrase({ respostas: { motivo: 'Prefere contar na sessão' }, perguntas: [c('nova', 'Às vezes', 'x', 'Ronca à noite?')] })).toBe('Prefere contar na sessão. Ronca à noite: às vezes.');
  });
});
