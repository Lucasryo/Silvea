import { describe, expect, it } from 'vitest';
import type { Campo } from '../faz/caso.svelte';
import type { Contexto, Faz } from '../faz/entende';
import { acende } from '../faz/acesa';
import { vira } from './lido';
import { sozinho, tituloDe } from './regra';

const campo = (k: string, mais: Partial<Campo> = {}): Campo => ({ k, nome: k, jeito: 'texto', v: k, t: k, de: 'da sua frase', trecho: k, ...mais });
const caso = (faz: Faz, mais: Partial<Record<string, Partial<Campo>>> = {}, pronto = true): Parameters<typeof sozinho>[0] => ({ faz, pronto, campos: ['quem', 'prof', 'tipo', 'quando'].map((k) => campo(k, mais[k])) });

describe('o que a conversa faz sem mais um toque', () => {
  it('faz o que foi dito inteiro e tem volta', () => {
    expect(sozinho(caso('marcar'))).toBe(true);
    expect(sozinho(caso('marcar', { quando: { de: 'você disse agora', trecho: undefined }, tipo: { de: 'você não disse', trecho: undefined } }))).toBe(true);
    expect(sozinho(caso('remarcar'))).toBe(true);
    expect(sozinho({ faz: 'tarefa', pronto: true, campos: [campo('texto')] })).toBe(true);
  });
  it('espera o toque quando adivinhou alguma coisa', () => {
    expect(sozinho(caso('marcar', { quando: { confere: '10:00 não está livre.' } }))).toBe(false);
    expect(sozinho(caso('marcar', { quando: { de: 'primeira vaga', trecho: undefined } }))).toBe(false);
    expect(sozinho(caso('marcar', { quem: { de: 'desta conversa', trecho: undefined } }))).toBe(false);
    expect(sozinho(caso('marcar', { prof: { de: 'da última visita', trecho: undefined } }))).toBe(false);
    expect(sozinho(caso('marcar', { quem: { v: null } }))).toBe(false);
    expect(sozinho(caso('marcar', {}, false))).toBe(false);
  });
  it('nunca assina, cobra, desmarca nem manda mensagem sozinha', () => {
    for (const f of ['receita', 'atestado', 'exame', 'encaminha', 'desmarcar', 'bloquear', 'receber', 'pix', 'despesa', 'recado', 'baixa', 'mensagem', 'imprimir', 'atraso'] as Faz[]) expect(sozinho(caso(f)), f).toBe(false);
  });
});

describe('a frase acesa', () => {
  it('parte a frase no que cada campo usou, sem perder letra', () => {
    const t = 'Marca o Lucas às 15h';
    const v = acende(t, [{ k: 'quem', trecho: 'lucas' }, { k: 'quando', trecho: 'as 15h' }]);
    expect(v.map((x) => x.t).join('')).toBe(t);
    expect(v.filter((x) => x.k)).toEqual([{ t: 'Lucas', k: 'quem' }, { t: 'às 15h', k: 'quando' }]);
  });
});

describe('o nome da conversa', () => {
  it('é a primeira frase, cortada na palavra', () => {
    expect(tituloDe('  marca  o Lucas ')).toBe('marca o Lucas');
    const t = tituloDe('marca o Lucas para o dia dezoito de outubro com a cardiologista de sempre e imprime');
    expect(t.length).toBeLessThanOrEqual(60);
    expect(t).toMatch(/\S\.\.\.$/);
  });
});

describe('o que a IA leu vira o mesmo passo das regras', () => {
  const c = { profissionais: [{ id: 'p1', nome: 'Dra. Marina' }], tipos: [{ id: 't1', nome: 'Consulta' }], equipe: [{ id: 'e1', nome: 'Bia' }], hoje: '2026-12-21', minuto: 620 } as unknown as Contexto;
  it('e id que não é da clínica cai fora', () => {
    const p = vira({ faz: 'marcar', frase: 'x', quem: 'Lucas', prof: 'outro', tipo: 't1', dia: '2027-01-20', hora: 600 }, c);
    expect(p.prof).toBeUndefined();
    expect(p).toMatchObject({ faz: 'marcar', quem: { v: 'Lucas', trecho: '' }, tipo: { v: 't1' }, dia: { v: '2027-01-20' }, hora: { v: 600 } });
    // Sem trecho da frase, nenhum campo conta como dito: a regra de fazer sozinho já não passa.
    expect(p.quem?.trecho).toBe('');
  });
  it('e para quem vai a tarefa', () => {
    expect(vira({ faz: 'tarefa', frase: 'x', para: 'e1' }, c).para?.v).toEqual({ id: 'e1', nome: 'Bia' });
    expect(vira({ faz: 'recado', frase: 'x', para: 'todos' }, c).para?.v).toEqual({ todos: true, nome: 'Toda a equipe' });
    expect(vira({ faz: 'recado', frase: 'x', para: 'ninguem' }, c).para).toBeUndefined();
  });
});
