import { describe, expect, it } from 'vitest';
import type { Compromisso, Espera, Profissional } from '../nucleo/tipos';
import { convite, pedido, quemCabe, type Vaga } from './vaga';

const F = 'America/Sao_Paulo';
const HOJE = '2026-12-21';
const v: Vaga = { inicio: '2026-12-21T18:00:00Z', fim: '2026-12-21T18:45:00Z', profissional_id: 'marina', sala_id: null, de: 'saiu' };
const marina = { id: 'marina', tipos: [{ id: 'consulta', duracao_min: 45 }, { id: 'longa', duracao_min: 90 }] } as unknown as Profissional;
const c = (id: string, quem: string, inicio: string, mais: Partial<Compromisso> = {}): Compromisso =>
  ({ id, paciente: { id: quem, nome: quem }, profissional_id: 'marina', tipo_id: 'consulta', inicio, fim: new Date(Date.parse(inicio) + 45 * 60_000).toISOString(), situacao: 'marcado', ...mais }) as Compromisso;
const e = (id: string, quem: string, mais: Partial<Espera> = {}): Espera =>
  ({ id, paciente: { id: quem, nome: quem }, profissional_id: null, tipo_id: 'consulta', preferencia: null, criado_em: '2026-12-10T12:00:00Z', versao: 1, ...mais });
const nomes = (es: Espera[], cs: Compromisso[]): string[] => quemCabe(v, es, cs, marina, HOJE, F).map((x) => x.paciente.nome);

describe('quemCabe', () => {
  it('põe a lista de espera antes, por ordem de chegada, e depois quem ganha mais dias', () => {
    expect(nomes([e('2', 'Bruno', { criado_em: '2026-12-15T12:00:00Z' }), e('1', 'Rosa')], [c('3', 'Igor', '2026-12-28T18:00:00Z'), c('4', 'Selma', '2027-01-11T18:00:00Z')]))
      .toEqual(['Rosa', 'Bruno', 'Selma', 'Igor']);
  });
  it('deixa de fora quem não cabe, quem espera outra pessoa e quem já vem no dia', () => {
    expect(nomes(
      [e('1', 'Longa', { tipo_id: 'longa' }), e('2', 'Do Davi', { profissional_id: 'davi' }), e('3', 'Vem hoje')],
      [c('4', 'Vem hoje', '2026-12-21T12:00:00Z'), c('5', 'Amanhã', '2026-12-22T18:00:00Z'), c('6', 'Outro', '2026-12-28T18:00:00Z', { profissional_id: 'davi' }), c('7', 'Faltou', '2026-12-28T18:00:00Z', { situacao: 'faltou' })],
    )).toEqual([]);
  });
  it('não oferece a vaga para quem acabou de sair dela, nem repete quem está nas duas listas', () => {
    expect(nomes([e('1', 'Nair'), e('2', 'Rosa')], [c('saiu', 'Nair', v.inicio, { situacao: 'cancelado' }), c('9', 'Rosa', '2026-12-30T18:00:00Z')])).toEqual(['Rosa']);
  });
  it('passa para depois quem pediu outra parte do dia', () => {
    expect(nomes([e('1', 'De manhã', { preferencia: 'De manhã' }), e('2', 'Tanto faz', { criado_em: '2026-12-20T12:00:00Z' })], [])).toEqual(['Tanto faz', 'De manhã']);
  });
  it('diz o porquê em dias', () => {
    expect(quemCabe(v, [], [c('3', 'Igor', '2026-12-28T18:00:00Z')], marina, HOJE, F)[0]!.porque).toContain('Adianta 7 dias');
  });
});

it('o convite diz o dia, a hora e quem atende', () => {
  expect(convite('Rosa Amaral', v, 'Dra. Marina', 'Lumiar', HOJE, F)).toBe('Oi, Rosa! Aqui é da Lumiar. Abriu um horário hoje às 15:00 com Dra. Marina. Quer ficar com ele? Me responda aqui que eu já separo.');
});

it('o pedido diz o dia, a hora e quem atende, e leva o endereço no fim', () => {
  const c = { paciente: { nome: 'Rosa Amaral' }, inicio: '2026-12-22T18:00:00Z' } as Compromisso;
  expect(pedido(c, 'Dra. Marina', 'Lumiar', 'https://x/p#1', '2026-12-21', 'America/Sao_Paulo')).toBe('Oi, Rosa! Aqui é da Lumiar. Você tem horário amanhã às 15:00 com Dra. Marina. Você vem? Responda por aqui: https://x/p#1');
  expect(pedido(c, 'Dra. Marina', 'Lumiar', 'https://x/p#1', '2026-12-21', 'America/Sao_Paulo', true)).toContain('É por vídeo, por este mesmo endereço, sem instalar nada. Você pode?');
});
