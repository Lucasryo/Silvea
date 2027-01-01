import { describe, expect, it, vi } from 'vitest';
import type { Perguntada } from '../nucleo/tipos';

vi.mock('../nucleo/sessao.svelte', () => ({ sessao: {} }));
const { semAlergia } = await import('./alergia');

const telas = import.meta.glob<string>('../**/*.svelte', { query: '?raw', import: 'default', eager: true });

describe('alergia', () => {
  it('nunca aparece cortada: a etiqueta que mostra a lista quebra a linha', () => {
    // `.etiqueta` não quebra a linha. Com quatro alergias, as duas últimas sumiam e a lista parecia completa.
    const mostram = Object.entries(telas).filter(([, t]) => /class=\{?\[?'?"?etiqueta[^>]*>(?:(?!<\/button>|<\/span>).)*Alergia a /s.test(t));
    expect(mostram.map(([f]) => f.split('/').pop()).sort()).toEqual(expect.arrayContaining(['DaPessoa.svelte', 'Ficha.svelte']));
    for (const [f, t] of mostram) expect(/\.etiqueta \{[^}]*white-space: normal/.test(t), f).toBe(true);
  });
});

describe('sem alergia na ficha', () => {
  it('negar é uma coisa, ninguém ter perguntado é outra, e a que foi contada vem antes das duas', () => {
    const p = { em: '2026-12-21T13:00:00Z', por: 'Marina' } as Perguntada;
    expect(semAlergia(p)).toBe('Nega alergia');
    expect(semAlergia(null)).toBe('Ninguém perguntou de alergia');
    expect(semAlergia(p, true)).toBe('Alergia ainda fora da ficha');
  });
  it('nenhuma tela da consulta, da receita e da infusão diz "sem alergia" a quem ninguém perguntou', () => {
    const minhas = Object.entries(telas).filter(([f]) => /^(?:\.\.\/(?:receita|infusao|pacientes)|\.)\//.test(f));
    expect(minhas.length).toBeGreaterThan(20);
    for (const [f, t] of minhas) expect(t, f).not.toMatch(/Sem alergia (?:registrada|no registro)/);
  });
});
