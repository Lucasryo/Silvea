import { describe, expect, it } from 'vitest';
import { escolheVagas, prazoProvavel, servicoDaVolta } from './retorno';

const F = 'America/Sao_Paulo';
/** Hora de São Paulo, em UTC. */
const v = (dia: string, h: number): { profissional_id: string; sala_id: null; inicio: string; fim: string } => ({ profissional_id: 'x', sala_id: null, inicio: `${dia}T${String(h + 3).padStart(2, '0')}:00:00Z`, fim: `${dia}T${String(h + 4).padStart(2, '0')}:00:00Z` });

describe('retorno', () => {
  it('o prazo vem do texto, do serviço e do costume, nesta ordem', () => {
    expect(prazoProvavel(90, 15, 'medica')).toBe(90);
    expect(prazoProvavel(null, 15, 'medica')).toBe(15);
    expect(prazoProvavel(undefined, null, 'medica')).toBe(30);
    expect(prazoProvavel(null, null, 'psicologia')).toBe(7);
  });
  it('o serviço é um que a pessoa faz', () => {
    const c = { id: 'c', nome: 'Consulta' }, r = { id: 'r', nome: 'Retorno' }, s = { id: 's', nome: 'Sessão' };
    expect(servicoDaVolta([c, r], 'c')).toBe(r);
    expect(servicoDaVolta([c, s], 's')).toBe(s);
    expect(servicoDaVolta([c, s], 'outro')).toBe(c);
    expect(servicoDaVolta([], 'c')).toBeUndefined();
  });
  it('propõe a mesma hora de hoje, no dia pedido', () => {
    const iguais = [v('2026-01-10', 10), v('2026-01-12', 10), v('2026-01-13', 10)];
    const soltas = [v('2026-01-12', 8), v('2026-01-12', 9), v('2026-01-12', 14), v('2026-01-13', 8)];
    const r = escolheVagas(iguais, soltas, '2026-01-12', F);
    expect(r.melhor).toBe(iguais[1]);
    expect(r.vagas).toEqual([iguais[0], iguais[1], soltas[2], iguais[2]]);
  });
  it('sem a mesma hora, fica com a mais perto do meio do dia pedido', () => {
    const r = escolheVagas([], [v('2026-01-11', 9), v('2026-01-12', 11), v('2026-01-14', 9)], '2026-01-12', F);
    expect(r.melhor?.inicio).toBe('2026-01-12T14:00:00Z');
    expect(escolheVagas([], [], '2026-01-12', F)).toEqual({ vagas: [], melhor: null });
  });
});
