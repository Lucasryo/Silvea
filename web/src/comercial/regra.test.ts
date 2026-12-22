import { describe, expect, it } from 'vitest';
import { agora, espera, mensagem, mostraFone, porque, rio, zap } from './regra';
import type { Contato, DaOrigem, Passo } from './tipos';

const c = (id: string, passo: Passo, o: Partial<Contato> = {}): Contato => ({
  id, nome: 'Lívia Sampaio', telefone: '11990000201', email: null, origem: null, indicado_por: null, interesse: 'Consulta', valor: null, passo,
  etapa: 'novo', motivo: null, chamar_em: null, responsavel: null, paciente: null, compromisso_id: null, marcado_para: null,
  criado_em: '2026-12-21T12:00:00Z', mudou_em: '2026-12-21T12:00:00Z', versao: 1, ...o,
});
const o = (nome: string | null, contatos: number, marcaram: number, vieram: number): DaOrigem => ({ origem_id: nome, nome, contatos, marcaram, vieram, desistiram: 0, gasto: null, recebido: null, custo_por_pessoa: null });

describe('quem pede resposta', () => {
  it('põe primeiro quem espera há mais tempo, depois o combinado, e deixa o futuro de fora', () => {
    const colunas = [
      { passo: 'novo' as const, quantos: 2, valor: 0, itens: [c('b', 'novo', { criado_em: '2026-12-21T13:00:00Z' }), c('a', 'novo')] },
      { passo: 'conversa' as const, quantos: 3, valor: 0, itens: [c('d', 'conversa', { chamar_em: '2026-12-21' }), c('e', 'conversa', { chamar_em: '2026-12-22' }), c('f', 'conversa')] },
    ];
    expect(agora({ colunas }, '2026-12-21').map((x) => x.id)).toEqual(['a', 'b', 'd']);
  });
  it('diz a espera sem susto e marca o atraso', () => {
    const t = Date.parse('2026-12-21T14:30:00Z');
    expect(espera('2026-12-21T14:29:30Z', t)).toBe('agora');
    expect(porque(c('a', 'novo'), '2026-12-21', t, 'America/Sao_Paulo')).toEqual({ t: 'Espera resposta há 2 h', tarde: true });
    expect(porque(c('a', 'conversa', { chamar_em: '2026-12-19' }), '2026-12-21', t, 'America/Sao_Paulo').tarde).toBe(true);
  });
});
describe('telefone e mensagem', () => {
  it('põe o 55 só quando falta', () => {
    expect(zap('11990000201', 'oi')).toBe('https://wa.me/5511990000201?text=oi');
    expect(zap('5511990000201', 'oi')).toBe('https://wa.me/5511990000201?text=oi');
    expect(mostraFone('5511990000201')).toBe('(11) 99000-0201');
  });
  it('fala o primeiro nome', () => expect(mensagem(c('a', 'novo'), 'Lumiar')).toContain('Oi, Lívia! Aqui é da Lumiar.'));
});
describe('rio', () => {
  it('usa a mesma escala nas três paradas e cabe inteiro', () => {
    const { faixas, totais } = rio([o('Google', 6, 3, 3), o(null, 4, 4, 0), o('Vazia', 0, 0, 0)]);
    expect(totais).toEqual([10, 7, 3]);
    expect(faixas.map((f) => f.nome)).toEqual(['Google', 'Não disse']);
    expect(faixas[0]!.a[1]).toBeCloseTo(faixas[0]!.a[0]! / 2);
    const fim = faixas[1]!;
    expect(fim.y[0]! + fim.a[0]!).toBeCloseTo(100);
    expect(faixas[0]!.y[0]).toBeCloseTo(0);
  });
  it('não quebra sem ninguém', () => expect(rio([]).faixas).toEqual([]));
});
