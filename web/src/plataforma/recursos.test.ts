import { expect, it } from 'vitest';
import { dizMapa, ficaria, porque, vira, type NaClinica } from './recursos';
import { atraso, conversa, inteira, lembrete, pedacoDe, type Fatura } from './sistema';

const n = (m: Partial<NaClinica> = {}): NaClinica => ({ usa: true, fora: null, no_plano: true, propria: null, excecao: 'plano', ate: null, versao: 0, lugar: 40, pediu: null, ...m });
const todas = { alcance: 'todas', porcentagem: 100 } as const;
it('diz por que a clínica tem ou não tem', () => {
  expect(porque(n())).toBe('Usa');
  expect(porque(n({ usa: false, fora: 'parado', excecao: 'ligado' }))).toBe('Parado em todas');
  expect(porque(n({ usa: false, fora: 'plano', no_plano: false }))).toBe('O plano não leva');
  expect(porque(n({ usa: false, fora: 'plano', excecao: 'fora' }))).toBe('Você tirou');
  expect(porque(n({ usa: false, propria: 'desligado' }))).toBe('Pode usar, e a gerência desligou');
  expect(porque(n({ excecao: 'ligado', ate: '2027-01-04' }))).toMatch(/^Experimenta até /);
});
it('a chave só cria exceção quando o plano não resolve sozinho', () => {
  expect(vira(n(), todas)).toEqual({ estado: 'fora' });
  expect(vira(n({ excecao: 'ligado', no_plano: false }), todas)).toEqual({ estado: 'plano' });
  expect(vira(n({ fora: 'plano', excecao: 'fora' }), todas)).toEqual({ estado: 'plano' });
  expect(vira(n({ fora: 'plano', no_plano: false }), todas)).toEqual({ estado: 'ligado' });
  expect(vira(n({ fora: 'ainda_nao' }), { alcance: 'parte', porcentagem: 10 })).toEqual({ estado: 'ligado' });
});
it('antes de confirmar, mostra quem fica com ele', () => {
  expect(ficaria(n(), { alcance: 'parte', porcentagem: 40 })).toBe(false);
  expect(ficaria(n(), { alcance: 'parte', porcentagem: 41 })).toBe(true);
  expect(ficaria(n({ excecao: 'ligado', no_plano: false }), { alcance: 'parte', porcentagem: 1 })).toBe(true);
  expect(ficaria(n({ excecao: 'ligado' }), { alcance: 'nenhuma', porcentagem: 0 })).toBe(false);
  expect(ficaria(n({ no_plano: false }), todas)).toBe(false);
});
it('a fileira se lê em voz alta', () => {
  expect(dizMapa('uupf')).toBe('2 usam, 1 pode e não usa e 1 de fora');
  expect(dizMapa('u')).toBe('1 usa');
});
it('a linha do dia tem todos os pedaços e o fato cai no lugar', () => {
  const v = inteira([{ i: 288, pedidos: 3, falhas: 0, recusas: 0, p95_ms: 9, telas: 1 }]);
  expect([v.length, v[287]!.pedidos, v[0]!.pedidos]).toEqual([288, 3, 0]);
  expect(pedacoDe('2026-12-21T12:00:00Z', '2026-12-21T13:00:00Z')).toBe(276);
  expect(pedacoDe('2026-12-19T12:00:00Z', '2026-12-21T13:00:00Z')).toBeNull();
});
it('o lembrete diz o valor, o mês e o atraso, sem travessão', () => {
  const f = { nome: 'Ipê', responsavel: 'Sofia Lins', valor: 12300, vence: '2026-12-10', situacao: 'aberta' } as Fatura;
  expect(atraso(f, '2026-12-21')).toBe(11);
  expect(atraso({ ...f, situacao: 'paga' }, '2026-12-21')).toBe(0);
  const t = lembrete(f, '2026-12-21', 'dezembro');
  for (const x of ['Sofia, ', 'Ipê', 'dezembro', 'venceu há 11 dias']) expect(t).toContain(x);
  expect(t).not.toMatch(/[—–]/);
  expect(conversa('11988887777', 'oi')).toBe('https://wa.me/5511988887777?text=oi');
});
