import { describe, expect, it } from 'vitest';
import { abre, coluna, explicado, manchete, mudou, nomeDe, oQueChegou, oQueVai, pergunta, somaProntas, vezes, type DoMes, type Pergunta } from './regra';

const prontas = { quantas: 3, entrou: 100, saiu: 50, novas: 1, pagam: 1, ja: 1 };
const mes = (m: string, x: Partial<DoMes> = {}): DoMes => ({ mes: m, entrou: 0, saiu: 0, andou: 0, linhas: 0, fechadas: 0, sem_nome: 0, quantas_sem_nome: 0, prontas, fatias: [], de_quem: [], para_quem: [], ...x });
const p = (x: Partial<Pergunta> = {}): Pergunta => ({ tipo: 'palpite', chave: '-jardim', entrou: false, quem: 'Jardim', categoria: 'aluguel', porque: null, quantas: 3, meses: 3, soma: 300, linhas: [{ id: 'a', dia: '2026-12-05', valor: -100, quem: 'Jardim', texto: '' }], opcoes: [], ...x });
const nb = (t: string): string => t.replaceAll('\u00a0', ' ');

describe('extrato', () => {
  it('conta o mês numa frase', () => {
    expect(nb(manchete(mes('2026-11', { entrou: 500_000, saiu: 300_000 }), '2026-12-21'))).toBe('Novembro deixou R$ 2.000');
    expect(nb(manchete(mes('2025-11', { entrou: 1000, saiu: 3000 }), '2026-12-21'))).toBe('Novembro de 2025 fechou R$ 20 no vermelho');
    expect(nb(manchete(mes('2026-12', { entrou: 500_000 }), '2026-12-21'))).toBe('Dezembro tem R$ 5.000 de sobra até aqui');
    expect(manchete(mes('2026-11', { andou: 1 }), '2026-12-21')).toBe('Novembro só teve dinheiro entre contas');
  });
  it('mostra treze meses, com o buraco do que falta', () => {
    const v = coluna([mes('2026-10'), mes('2026-12')], '2026-12');
    expect([v.length, v[0]!.mes, v[12]!.mes]).toEqual([13, '2025-12', '2026-12']);
    expect(v.filter((x) => x.m).map((x) => x.mes)).toEqual(['2026-10', '2026-12']);
    expect(abre([mes('2026-10'), mes('2026-11')], '2026-12')).toBe('2026-11');
    expect(abre([], null)).toBeNull();
  });
  it('compara com o mês anterior só quando importa', () => {
    const f = { categoria: 'material', entrou: false, valor: 150_000, quantas: 2 };
    const antes = mes('2026-10', { fatias: [{ ...f, valor: 100_000 }] });
    expect(nb(mudou(f, antes, false)!.diz)).toBe('R$ 500 a mais que outubro');
    expect(mudou(f, antes, false)!.pesa).toBe(true);
    expect(mudou({ ...f, valor: 104_000 }, antes, false)).toBeNull();
    expect(mudou(f, antes, true)).toBeNull();
    expect(mudou({ ...f, categoria: 'impostos' }, antes, false)).toBeNull();
  });
  it('faz a pergunta certa', () => {
    expect(pergunta(p())).toBe('É aluguel?');
    expect(pergunta(p({ chave: '+*', entrou: true, categoria: 'atendimentos' }))).toBe('É tudo atendimento?');
    expect(pergunta(p({ tipo: 'aberta', categoria: null }))).toBe('O que é isto?');
    const o = { id: 'x', descricao: 'Consulta', nome: 'Nair Coelho', vence_em: '2026-12-20', versao: 1, valor: 400 };
    expect(pergunta(p({ tipo: 'conta', entrou: true, opcoes: [o] }))).toBe('É de Nair Coelho, Consulta?');
    expect(pergunta(p({ tipo: 'conta', entrou: true, opcoes: [o, o] }))).toBe('Qual destas contas ele paga?');
    expect(vezes(p())).toBe('3 vezes, em 3 meses');
  });
  it('diz o que vai para o caixa e o que chegou', () => {
    expect(oQueVai(prontas)).toBe('1 lançamento novo, 1 conta paga e 1 que já estava no caixa ou só mudou de conta');
    expect(somaProntas([mes('a'), mes('b')]).quantas).toBe(6);
    expect(explicado(mes('a', { entrou: 80, saiu: 20, sem_nome: 25 }))).toBe(0.75);
    expect(nomeDe(null)).toBe('Ainda sem nome');
    expect(nomeDe('contas_da_casa')).toBe('Luz, água e internet');
    const x = { conta_id: 'c', conta: 'Conta final 2345', nova: true, linhas: 10, novas: 4, de: '2026-11-01', ate: '2026-11-30' };
    expect(oQueChegou({ tipo: 'extrato', chegou: [x] })).toMatch(/^Conta final 2345\. 4 linhas novas, 6 já estavam aqui\. /);
    expect(oQueChegou({ tipo: 'maquininha', chegou: [{ ...x, conta: null, novas: 0 }] })).toMatch(/^Já estava tudo aqui/);
    expect(oQueChegou({ tipo: 'repetido', chegou: [] })).toBe('Este arquivo já tinha chegado.');
  });
});
