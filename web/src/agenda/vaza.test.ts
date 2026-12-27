import { describe, expect, it } from 'vitest';
import type { Compromisso, Espera, Profissional } from '../nucleo/tipos';
import { deCadaDez, parte, passo, perdidoMarcado, pior, proximo, serve, type Celula } from './vaza';

const F = 'America/Sao_Paulo';
const cel = (dia: number, hora: number, m: Partial<Celula['conta']>): Celula => ({ dia, hora, conta: { aberto_min: 0, usado_min: 0, vazio_min: 0, falta_min: 0, desmarcou_min: 0, faltas: 0, desmarcados: 0, vieram: 0, atrasados: 0, atraso_min: 0, ...m } });
const marina = { id: 'marina', sala_id: null, tipos: [{ id: 'consulta', duracao_min: 30 }], expediente: [{ dia: 4, de_min: 840, ate_min: 1080 }] } as unknown as Profissional;

describe('onde a agenda vaza', () => {
  it('o que mais pesa é o tempo parado, não a porcentagem de uma hora quase fechada', () => {
    const v = [cel(4, 14, { aberto_min: 480, vazio_min: 240 }), cel(6, 11, { aberto_min: 30, vazio_min: 30 })];
    expect(pior(v, 'tudo').map((x) => x.dia)).toEqual([4, 6]);
    expect([parte(v[0]!, 'tudo'), parte(v[1]!, 'tudo')]).toEqual([0.5, 1]);
    expect([passo(0, 1), passo(0.01, 1), passo(0.5, 1), passo(1, 1)]).toEqual([0, 1, 3, 5]);
  });
  it('arredondar não diz que tudo parou quando houve gente', () => {
    expect([[0, 600], [300, 600], [590, 600], [600, 600], [2, 600]].map(([p, a]) => deCadaDez(p!, a!))).toEqual(['Toda hora aberta teve gente.', 'De cada 10 horas abertas, 5 ficaram paradas.', 'De cada 100 horas abertas, 98 ficaram paradas.', 'Nenhuma hora aberta teve gente.', 'De cada 100 horas abertas, menos de uma ficou parada.']);
  });
  it('dinheiro perdido é só do que estava marcado', () => {
    expect(perdidoMarcado([{ ...cel(1, 8, {}), valor: { falta: 100, desmarcou: 50, vazio: 900 } }, cel(1, 9, {})])).toBe(150);
  });
  it('acha a próxima quinta às 14h que está livre, pulando a que tem gente', () => {
    const cheio = { compromissos: [{ profissional_id: 'marina', situacao: 'marcado', inicio: '2026-12-24T17:00:00Z', fim: '2026-12-24T18:00:00Z' }] as Compromisso[], bloqueios: [] };
    const agora = Date.parse('2026-12-21T13:20:00Z');
    expect(proximo(4, 14, [marina], { compromissos: [], bloqueios: [] }, '2026-12-21', 4, F, agora)?.inicio).toBe('2026-12-24T17:00:00Z');
    expect(proximo(4, 14, [marina], cheio, '2026-12-21', 4, F, agora)?.inicio).toBe('2026-12-31T17:00:00Z');
    const antes = { ...cheio, compromissos: [{ ...cheio.compromissos[0]!, inicio: '2026-12-24T17:45:00Z' }] };
    expect(proximo(4, 14, [marina], antes, '2026-12-21', 4, F, agora)).toEqual({ inicio: '2026-12-24T17:00:00Z', profissional_id: 'marina', cabe_min: 45 });
    expect(proximo(2, 14, [marina], cheio, '2026-12-21', 4, F, agora)).toBeNull();
  });
  it('da espera, só quem pode naquele dia e naquela parte do dia', () => {
    const e = (id: string, m: Partial<Espera>): Espera => ({ id, paciente: { id, nome: id }, profissional_id: null, tipo_id: 'consulta', preferencia: null, criado_em: '2026-12-01T12:00:00Z', versao: 1, ...m });
    const v = [e('Rosa', { dias: [4], periodos: ['tarde'] }), e('Igor', { dias: [2] }), e('Lia', { periodos: ['manha'] }), e('Caio', {}), e('Do Davi', { profissional_id: 'davi' })];
    expect(serve(v, '2026-12-24T17:00:00Z', marina, F).map((x) => x.id)).toEqual(['Rosa', 'Caio']);
    expect(serve(v, '2026-12-24T17:00:00Z', marina, F, 15)).toEqual([]);
  });
});
