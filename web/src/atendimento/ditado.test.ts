import { describe, expect, it } from 'vitest';
import { ordemDe, pontua } from './ditado';

describe('ditado', () => {
  it('pontuação falada vira sinal e a frase nova começa com maiúscula', () => {
    expect(pontua('dor lombar há dez dias vírgula sem febre ponto pressão boa ponto final')).toBe('Dor lombar há dez dias, sem febre. Pressão boa.');
    expect(pontua('melhorou ponto final volta em 30 dias ponto')).toBe('Melhorou. Volta em 30 dias.');
    expect(pontua('tem febre ponto de interrogação não ponto')).toBe('Tem febre? Não.');
  });
  it('linha e parágrafo novos', () => {
    expect(pontua('sem queixas nova linha pressão 12 por 8 novo parágrafo retorno em um mês')).toBe('Sem queixas\nPressão 12 por 8\n\nRetorno em um mês');
  });
  it('ponto de costura e ponto que dói continuam palavra', () => {
    expect(pontua('levou dois pontos na testa')).toBe('Levou dois pontos na testa');
    expect(pontua('retirei os dois pontos')).toBe('Retirei os dois pontos');
    expect(pontua('dói sempre no mesmo ponto')).toBe('Dói sempre no mesmo ponto');
    expect(pontua('ponto doloroso no ombro')).toBe('Ponto doloroso no ombro');
    expect(pontua('palpo ponto gatilho no trapézio')).toBe('Palpo ponto gatilho no trapézio');
    expect(pontua('ponto', 'Repouso')).toBe('.');
    expect(pontua('ponto volta em um mês', 'Repouso')).toBe('. Volta em um mês');
    expect(pontua('conduta dois pontos repouso')).toBe('Conduta: repouso');
  });
  it('encaixa no que já estava escrito', () => {
    expect(pontua('sem febre', 'Dor de garganta,')).toBe(' sem febre');
    expect(pontua('vírgula sem febre', 'Dor de garganta')).toBe(', sem febre');
    expect(pontua('volta em um mês', 'Repouso.')).toBe(' Volta em um mês');
    expect(pontua('joelho', 'Dor no ', 'direito')).toBe('joelho ');
    expect(pontua('37 vírgula 5')).toBe('37,5');
    expect(pontua('  ')).toBe('');
  });
  it('ordens não entram no texto', () => {
    expect(ordemDe('Próxima lacuna.')).toBe('lacuna');
    expect(ordemDe('apaga isso')).toBe('apaga');
    expect(ordemDe('pedi para apagar isso da ficha')).toBeNull();
  });
});
