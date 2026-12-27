import { describe, expect, it } from 'vitest';
import type { Compromisso, Espera, Profissional } from '../nucleo/tipos';
import { comecoPara, convite, falaQuando, nomesDe, pedido, quemCabe, quemEspera, recadoDaFalta, tresPerto, type Vaga } from './vaga';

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

describe('quando a pessoa da espera pode vir', () => {
  it('fala os dias na ordem da semana, a parte do dia e o aviso', () => {
    expect(falaQuando({ dias: [4, 0, 2], periodos: ['tarde'], aviso_min: 120 })).toBe('terça, quinta e domingo, de tarde, com 2 h de aviso');
    expect(falaQuando({ dias: null, periodos: null, aviso_min: 1440 })).toBe('com 1 dia de aviso');
    expect(falaQuando({ dias: [], periodos: null, aviso_min: null })).toBe('');
  });
  it('quem não pode naquele dia, naquela hora ou com tão pouco aviso não é oferecido', () => {
    const agora = Date.parse('2026-12-21T17:00:00Z');
    const lista = quemCabe(v, [e('1', 'Só terça', { dias: [2] }), e('2', 'Só de manhã', { periodos: ['manha'] }), e('3', 'Um dia antes', { aviso_min: 1440 }), e('4', 'Serve', { dias: [1], periodos: ['tarde'], aviso_min: 30, criado_em: '2026-12-20T12:00:00Z' })], [], marina, HOJE, F, agora);
    expect(lista.map((x) => x.paciente.nome)).toEqual(['Serve']);
  });
  it('o pedaço que segue livre depois da vaga conta para quem precisa de mais tempo', () => {
    expect(nomes([e('1', 'Longa', { tipo_id: 'longa' })], [])).toEqual([]);
    expect(quemCabe({ ...v, livre_min: 90 }, [e('1', 'Longa', { tipo_id: 'longa' })], [], marina, HOJE, F).map((x) => x.minutos)).toEqual([90]);
  });
});

describe('quem da espera cabe num pedaço livre', () => {
  const q = { dia: HOJE, hoje: HOJE, agora: 620 };
  const tudo = { dias: null, periodos: null, aviso_min: null };
  it('começa na primeira hora que serve ao que a pessoa pediu', () => {
    const f = { de: 660, ate: 900 };
    expect(comecoPara(tudo, f, 45, q)).toBe(660);
    expect(comecoPara({ ...tudo, periodos: ['tarde'] }, f, 45, q)).toBe(720);
    expect(comecoPara({ ...tudo, aviso_min: 120 }, f, 45, q)).toBe(750);
    expect(comecoPara({ ...tudo, dias: [2] }, f, 45, q)).toBeNull();
    expect(comecoPara({ ...tudo, periodos: ['tarde'] }, { de: 660, ate: 740 }, 45, q)).toBeNull();
  });
  it('separa pela hora e deixa de fora quem já vem no dia', () => {
    const l = quemEspera(marina, { de: 660, ate: 900 }, [e('1', 'Rosa'), e('2', 'De tarde', { periodos: ['tarde'] }), e('3', 'Vem hoje')], new Set(['Vem hoje']), q);
    expect(l.map((x) => [x.min, x.quem.map((y) => y.paciente.nome)])).toEqual([[660, ['Rosa']], [720, ['De tarde']]]);
  });
  it('diz dois nomes e quantos mais', () => {
    expect(nomesDe([e('1', 'Rosa'), e('2', 'Bruno')])).toBe('Rosa e Bruno');
    expect(nomesDe([e('1', 'Rosa'), e('2', 'Bruno'), e('3', 'Selma')])).toBe('Rosa, Bruno e mais 1');
  });
});

describe('quem faltou', () => {
  const x = (inicio: string): { inicio: string } => ({ inicio });
  it('ganha três dias diferentes, cada um na hora mais parecida com a de antes', () => {
    const livres = [x('2026-12-22T11:00:00Z'), x('2026-12-22T17:30:00Z'), x('2026-12-23T18:00:00Z'), x('2026-12-24T11:00:00Z'), x('2026-12-28T18:30:00Z')];
    expect(tresPerto(livres, v.inicio, F).map((y) => y.inicio)).toEqual(['2026-12-22T17:30:00Z', '2026-12-23T18:00:00Z', '2026-12-28T18:30:00Z']);
  });
  it('recebe uma mensagem sem cobrança', () => {
    const m = recadoDaFalta('Rosa Amaral', v.inicio, [x('2026-12-22T18:00:00Z')], 'Dra. Marina', 'Lumiar', HOJE, F);
    expect(m).toBe('Oi, Rosa! Aqui é da Lumiar. Sentimos sua falta hoje às 15:00. Quer marcar outro horário? Tenho amanhã às 15:00, com Dra. Marina. Fica bom para você?');
  });
});
