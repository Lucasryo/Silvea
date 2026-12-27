import { describe, expect, it } from 'vitest';
import { daParaChamar, passoDaEspera } from './passo';

const AGORA = Date.parse('2026-12-21T13:20:00Z');
const c = (situacao: 'marcado' | 'chegou' | 'atendimento' | 'finalizado', comecou_em: string | null = null) => ({ situacao, comecou_em });

describe('quem pode ser chamado na tela', () => {
  it('toda pessoa que chegou, e ninguém que ainda não veio ou já saiu', () => {
    expect(daParaChamar(c('chegou'), false, AGORA)).toBe(true);
    expect(daParaChamar(c('marcado'), false, AGORA, true)).toBe(false);
    expect(daParaChamar(c('finalizado'), true, AGORA, true)).toBe(false);
  });
  it('quem entrou em atendimento por engano ainda pode', () => {
    expect(daParaChamar(c('atendimento', '2026-12-21T13:18:00Z'), false, AGORA)).toBe(true);
    expect(daParaChamar(c('atendimento', '2026-12-21T12:50:00Z'), false, AGORA)).toBe(false);
    expect(daParaChamar(c('atendimento', '2026-12-21T12:50:00Z'), false, AGORA, true)).toBe(true);
    expect(daParaChamar(c('atendimento', '2026-12-21T12:50:00Z'), true, AGORA)).toBe(true);
  });
});

describe('o botão da recepção', () => {
  it('com televisão, primeiro chama e depois diz que entrou', () => {
    expect(passoDaEspera({ televisao: true, ja: false, chama: true })).toBe('chama');
    expect(passoDaEspera({ televisao: true, ja: true, chama: true })).toBe('entra');
  });
  it('sem televisão, ou sem poder chamar, não promete chamada', () => {
    expect(passoDaEspera({ televisao: false, ja: false, chama: true })).toBe('entra');
    expect(passoDaEspera({ televisao: true, ja: false, chama: false })).toBe('entra');
  });
});
