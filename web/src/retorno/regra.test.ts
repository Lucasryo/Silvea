import { describe, expect, it } from 'vitest';
import { escada, frase, type Caso, type Retorno } from './regra';

const caso = (quando: string, recebido: number, tipo: Caso['tipo'] = 'espera'): Caso => ({ tipo, compromisso_id: quando, orcamento_id: null, paciente_id: null, paciente: null, profissional: null, desde: quando, quando, recebido });
const r = (casos: Caso[], mensalidade: number | null): Retorno => ({
  de: '2026-12-01', ate: '2026-12-31', casos, cortada: false, mensalidade, total: { quantos: casos.length, recebido: 0 },
  grupos: [{ tipo: 'orcamento', quantos: casos.filter((c) => c.tipo === 'orcamento').length, recebido: 0 }],
});
const dias = ['2026-12-01', '2026-12-02', '2026-12-03', '2026-12-04'];

describe('retorno', () => {
  it('soma dia a dia na hora da clínica e acha o dia em que passou da mensalidade', () => {
    // 01h da manhã em UTC ainda é o dia anterior aqui.
    const x = escada(r([caso('2026-12-02T01:00:00Z', 700), caso('2026-12-03T15:00:00Z', 500)], 1200), dias, '2026-12-03', 'America/Sao_Paulo');
    expect(x.degraus.map((d) => d.soma)).toEqual([700, 700, 1200]);
    expect(x.pagou).toBe(2);
  });
  it('sem mensalidade conhecida não inventa o dia', () => {
    expect(escada(r([caso('2026-12-02T15:00:00Z', 9)], null), dias, '2026-12-04', 'America/Sao_Paulo').pagou).toBe(-1);
  });
  it('a frase fala de gente e respeita o singular', () => {
    expect(frase(r([], 1))).toBe('Ninguém voltou por aqui neste mês ainda');
    expect(frase(r([caso('a', 1)], 1))).toBe('1 consulta aconteceu porque alguém foi atrás');
    expect(frase(r([caso('a', 1), caso('b', 1, 'orcamento')], 1))).toBe('1 consulta e 1 orçamento aconteceram porque alguém foi atrás');
  });
});
