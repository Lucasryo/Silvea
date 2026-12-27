import { describe, expect, it } from 'vitest';
import type { Campo } from '../faz/caso.svelte';
import { monta, mostra, porques } from './monta';

const c = (k: string, t: string, mais: Partial<Campo> = {}): Campo => ({ k, nome: k, jeito: 'escolha', v: t, t, de: 'da sua frase', ...mais });
const le = (f: ReturnType<typeof monta>): string => [f.abre, ...f.pecas.map((p) => `${p.antes} [${mostra(p.c)}]`.trim())].join(' ');

describe('o pedido lido de volta', () => {
  it('sai na ordem de quem fala, venha como vier', () => {
    expect(le(monta('marcar', 'Marcar horário', [c('quem', 'Nair'), c('prof', 'Dra. Marina'), c('tipo', 'Consulta'), c('quando', 'Quarta às 10:00')]))).toBe('Marcar [Consulta] para [Nair] com [Dra. Marina] [quarta às 10:00]');
    expect(le(monta('atestado', 'Atestado', [c('quem', 'Nair'), c('dias', '2 dias')]))).toBe('Atestado para [Nair] de [2 dias]');
    expect(le(monta('tarefa', 'Pedir para a recepção', [c('para', 'Recepção'), c('quem', 'Nair')]))).toBe('Pedir para [Recepção] sobre [Nair]');
    expect(le(monta('tarefa', 'Tarefa', [c('para', 'Você')]))).toBe('Tarefa para [Você]');
  });
  it('pergunta o que falta e põe o texto corrido embaixo', () => {
    const f = monta('mensagem', 'Mensagem', [c('quem', '', { v: null }), c('texto', 'Oi', { jeito: 'texto' })]);
    expect(le(f)).toBe('Mensagem para [quem?]');
    expect(f.textos.map((x) => x.k)).toEqual(['texto']);
  });
  it('nenhum campo se perde', () => {
    const v = [c('quem', 'Nair'), c('nota', 'x'), c('quando', 'y')];
    expect(monta('marcar', '', v).pecas.map((p) => p.c)).toEqual(expect.arrayContaining(v));
  });
  it('diz por que completou sozinha', () => {
    expect(porques([c('quem', 'Nair'), c('prof', 'Dra. Marina', { de: 'faz Cardiologia' }), c('tipo', 'Consulta', { de: 'você não disse' })])).toEqual(['Dra. Marina: faz Cardiologia']);
  });
});
