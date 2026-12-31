import { describe, expect, it } from 'vitest';
import type { Compromisso } from '../nucleo/tipos';
import { blocos, comoAClinica, daClinica, diasFechados, falta, foraDoTurno, fraseDoTurno, quantosDias, segueAClinica, turnos, viraDia } from './turno';

const t = (dia: number, de_min: number, ate_min: number): { dia: number; de_min: number; ate_min: number } => ({ dia, de_min, ate_min });
/** Segunda e terça com almoço, sexta só de manhã. */
const DELA = [t(1, 480, 720), t(1, 780, 1080), t(2, 480, 720), t(2, 780, 1080), t(5, 480, 720)];

describe('o horário de quem atende', () => {
  it('junta os dias iguais e volta sem perder nada', () => {
    const b = blocos(DELA);
    expect(b).toEqual([{ dias: [1, 2], de_min: 480, ate_min: 1080, pausas: [{ de_min: 720, ate_min: 780 }] }, { dias: [5], de_min: 480, ate_min: 720, pausas: [] }]);
    expect(turnos(b)).toEqual(DELA);
    const tres = [t(1, 480, 600), t(1, 630, 720), t(1, 780, 900)];
    expect(turnos(blocos(tres))).toEqual(tres);
  });
  it('diz em uma frase', () => {
    expect(fraseDoTurno(DELA)).toBe('Segunda e terça, das 08:00 às 18:00, com pausa das 12:00 às 13:00. Sexta, das 08:00 às 12:00.');
    expect(fraseDoTurno([])).toBe('Sem horário na agenda.');
  });
  it('um dia mora num bloco só', () => {
    const b = viraDia(blocos(DELA), 1, 2);
    expect(b.map((x) => x.dias)).toEqual([[1], [2, 5]]);
    expect(viraDia(b, 1, 2).map((x) => x.dias)).toEqual([[1], [5]]);
  });
  it('confere antes de guardar', () => {
    const b = blocos(DELA);
    expect(falta(b)).toBe('');
    expect(falta([])).toBe('Escolha ao menos um dia.');
    expect(falta([{ ...b[0]!, ate_min: 400 }])).toBe('O fim vem depois do começo.');
    expect(falta([{ ...b[0]!, pausas: [{ de_min: 1050, ate_min: 1100 }] }, b[1]!])).toBe('A pausa fica dentro do horário. Segunda e terça.');
    expect(falta([{ ...b[0]!, pausas: [{ de_min: 780, ate_min: 720 }] }])).toBe('A pausa acaba depois de começar.');
  });
  it('sabe quem acompanha a clínica, com ou sem pausa', () => {
    const clinica = [t(1, 480, 1080), t(2, 480, 1080), t(5, 480, 720)];
    expect(daClinica(DELA)).toEqual(clinica);
    expect(segueAClinica(DELA, clinica)).toBe(true);
    expect(segueAClinica(DELA, clinica.slice(0, 2))).toBe(false);
    expect(turnos(comoAClinica(blocos([t(1, 480, 720), t(1, 780, 1080)]), clinica))).toEqual(DELA);
  });
  it('acha quem ficaria de fora', () => {
    // 05/01/2026 é segunda. A hora vem em UTC, três à frente.
    const c = (h: string, mais: object = {}): Compromisso => ({ inicio: `2026-01-05T${h}:00Z`, fim: `2026-01-05T${h.slice(0, 2)}:59:00Z`, situacao: 'marcado', ...mais }) as unknown as Compromisso;
    const v = [c('13:00'), c('15:00'), c('15:00', { encaixe: true }), c('15:00', { situacao: 'cancelado' }), c('22:00')];
    expect(foraDoTurno(v, DELA, 'America/Sao_Paulo')).toEqual([v[1], v[4]]);
  });
  it('diz os dias de férias, e só os inteiros', () => {
    const b = (inicio: string, fim: string): string | null => diasFechados({ inicio, fim }, 'America/Sao_Paulo');
    expect(b('2026-01-05T03:00:00Z', '2026-01-21T03:00:00Z')).toBe('de 5 a 20 de janeiro');
    expect(b('2026-01-20T03:00:00Z', '2026-02-04T03:00:00Z')).toBe('de 20 de janeiro a 3 de fevereiro');
    expect(b('2026-01-05T03:00:00Z', '2026-01-06T03:00:00Z')).toBe('5 de janeiro');
    expect(b('2026-01-05T15:00:00Z', '2026-01-05T16:00:00Z')).toBeNull();
    expect([quantosDias('2026-01-05', '2026-01-05'), quantosDias('2026-02-27', '2026-03-02')]).toEqual([1, 4]);
  });
});
