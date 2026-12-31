import { describe, expect, it } from 'vitest';
import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
import { falta, mudaPlano, ondeCabe, pagou } from './dados';
import { telefone } from './sistema';

const plano = (id: string, preco: number, ate: number | null, fora: string[] = []): Plano => ({ id, nome: id, preco, usuarios_ate: ate, fora }) as unknown as Plano;
const planos = [plano('Um', 10000, 1, ['a', 'b']), plano('Dois', 25000, 5)];
const c = (x: Partial<ClinicaDaPlataforma> = {}): ClinicaDaPlataforma => ({ plano: { id: 'Dois', nome: 'Dois' }, valor: null, a_mais: 0, a_mais_valor: 0, usuarios: 1, pedidos: [], ...x }) as ClinicaDaPlataforma;
const mes = (situacao: 'paga' | 'perdoada' | 'aberta', vence: string, em: string | null = null) => ({ mes: { situacao, vence, em }, sozinha: false, antes: null, chamados: 0 });

describe('se a clínica está em dia', () => {
  it('pagou, vence, atrasou ou ainda não paga', () => {
    expect(pagou(c({ em_dia: mes('paga', '2026-12-10', '2026-12-05') }), '2026-12-20')).toEqual({ t: 'Pagou em 05/12', tom: 'feito' });
    expect(pagou(c({ em_dia: mes('aberta', '2026-12-25') }), '2026-12-20').t).toBe('Vence em 25/12');
    expect(pagou(c({ em_dia: mes('aberta', '2026-12-20') }), '2026-12-20').t).toBe('Vence hoje');
    expect(pagou(c({ em_dia: mes('aberta', '2026-12-10') }), '2026-12-20')).toEqual({ t: 'Atrasada há 10 dias', tom: 'critico' });
    expect(pagou(c({ em_dia: null }), '2026-12-20').t).toBe('Ainda não paga');
  });
  it('quem paga no cartão só deve quando o cartão não passou', () => {
    const m = { ...mes('aberta', '2026-12-10'), sozinha: true };
    expect(pagou(c({ em_dia: m }), '2026-12-20')).toEqual({ t: 'No cartão, ainda não cobrou', tom: '' });
    expect(pagou(c({ em_dia: { ...m, recusou: true } }), '2026-12-20').t).toBe('O cartão não passou');
  });
  it('mês velho aberto fala mais alto do que este mês pago', () => {
    const antes = { meses: 1, valor: 100, desde: '2026-11-10' };
    expect(pagou(c({ em_dia: { ...mes('paga', '2026-12-10', '2026-12-05'), antes } }), '2026-12-20').t).toBe('Deve 1 mês, desde 10/11');
    expect(pagou(c({ em_dia: { ...mes('aberta', '2026-12-10'), antes } }), '2026-12-20').t).toBe('Deve 2 meses, desde 10/11');
  });
});
describe('o que falta e o que muda', () => {
  it('chamado, pedido e plano cheio levam ao lugar que resolve', () => {
    expect(falta(c({ usuarios: 5, pedidos: ['x'], em_dia: { ...mes('paga', '2026-12-10'), chamados: 2 } }), 5).map((x) => x.v)).toEqual(['chamados', 'recursos', 'limites']);
    expect(falta(c(), 1)).toEqual([]);
  });
  it('trocar de plano diz preço, lugar, recursos e o cartão antes de valer', () => {
    const l = mudaPlano(c({ em_dia: { ...mes('paga', '2026-12-10'), sozinha: true } }), planos, 'Um')!.linhas.join(' ');
    expect(l).toMatch(/Passa de .*250.* para .*100.* por mês/);
    expect(l).toContain('Cabe uma pessoa');
    // O combinado só com ela continua valendo no plano novo.
    expect(mudaPlano(c({ cabem: 12 }), planos, 'Um')!.linhas.join(' ')).toContain('Cabem 12 pessoas');
    expect(mudaPlano(c({ cabem: 5 }), planos, 'Um')!.linhas.join(' ')).toContain('Cabe uma pessoa');
    expect(l).toContain('Deixa de usar 2 recursos');
    expect(l).toContain('valor antigo');
    expect(mudaPlano(c({ valor: 9900 }), planos, 'Um')!.linhas[0]).toContain('combinado');
    // O que ficou de quando o plano mudou não vai junto na troca.
    const l3 = mudaPlano(c({ cabem: 12, valor: 9900, de_antes: { limites: { pessoas: 12 }, leva: [], leva_ids: [], valor: true } }), planos, 'Um')!.linhas.join(' ');
    expect(l3).toContain('Cabe uma pessoa');
    expect(l3).not.toContain('combinado');
    // O recurso guardado ela usa hoje: na troca perde, e não ganha.
    const noUm = c({ plano: { id: 'Um', nome: 'Um' }, de_antes: { limites: {}, leva: ['A'], leva_ids: ['a'], valor: false } });
    expect(mudaPlano(noUm, planos, 'Dois')!.linhas.join(' ')).toContain('Ganha 1 recurso');
    expect(mudaPlano(noUm, [...planos, plano('Tres', 100, 5, ['a', 'b'])], 'Tres')!.linhas.join(' ')).toContain('Deixa de usar 1 recurso');
  });
});

it('telefone se lê em pedaços', () => expect(['11900000006', '1130000000', '5511900000006'].map(telefone)).toEqual(['(11) 90000-0006', '(11) 3000-0000', '5511900000006']));
it('onde a clínica cabe é o menor plano à venda com folga, em qualquer ordem', () => {
  const l = [plano('Rede', 1, 10), plano('Um', 1, 1), plano('Dois', 1, 5)].map((p) => ({ ...p, no_site: true }));
  expect([3, 4, 8].map((n) => ondeCabe(l, n)?.nome)).toEqual(['Dois', 'Rede', undefined]);
  expect(ondeCabe(l.map((p) => ({ ...p, no_site: p.nome !== 'Dois' })), 3)?.nome).toBe('Rede');
});
