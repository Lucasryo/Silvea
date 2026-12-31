import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ESTADOS } from '../../falso/assinatura.mjs';
import type { Modulo } from '../nucleo/tipos';
import { situa, type Conta, type PlanoParaAssinar } from './assinatura';
import { aoEscolher, comeca, dizPlano, dizTroca, linhasDa, maximo, nadaMuda, noBotao, perde, precisa, ultima, valeu, vende, type ContaDaTroca } from './mudar';

const limpo = (t: string): string => t.replaceAll('\u00a0', ' ');
const P = (id: string, nome: string, valor: number, ate: number | null, pessoa: number | null, fora: string[] = []): PlanoParaAssinar => ({ id, nome, valor, so_plano: valor, ate, pessoa, cabe: true, fora });
/** Na Clínica, que leva três, com uma pessoa a mais: cabem quatro, e são quatro. */
const conta = (x: Partial<Conta> = {}): Conta => ({
  ligada: true, so_leitura: false, teste: null, plano: { id: 'clinica', nome: 'Clínica' }, pessoas: 4, comeca_em: null, abertas: false, faturas: [], termos: { versao: '2026-12-30', partes: [] },
  assinatura: { situacao: 'ativa', plano: { id: 'clinica', nome: 'Clínica' }, valor: 22200, como: 'cartao', final: '4242', cobra_em: '2027-01-12', pago_ate: '2027-01-12', cancela_em: null, atrasada_desde: null, leitura_em: null, versao: 1 },
  muda: true, a_mais: { tem: 1, ate: 3 }, troca: null,
  planos: [P('essencial', 'Essencial', 11100, 1, null, ['repasses', 'api']), P('clinica', 'Clínica', 22200, 4, 4400, ['api']), P('rede', 'Rede', 33300, 10, 5500)], ...x,
});
const plano = (c: Conta, id: string): PlanoParaAssinar => c.planos.find((p) => p.id === id)!;
const troca = (x: Partial<ContaDaTroca> = {}): ContaDaTroca => ({ plano: { id: 'rede', nome: 'Rede' }, a_mais: 0, ate: 10, por_mes: 33300, cheio: 33300, desconto_ate: null, agora: 5500, quando: null, cobra_em: '2027-01-12', em: 7, ...x });

describe('o que cabe em cada plano', () => {
  it('conta as pessoas a mais que dá para comprar, sem contar duas vezes as que a clínica já tem', () => {
    const c = conta();
    expect(precisa(c, plano(c, 'clinica'))).toBe(1);
    expect(precisa(c, plano(c, 'rede'))).toBe(0);
    expect(precisa(c, plano(c, 'essencial'))).toBeNull();
    expect(dizPlano(c, plano(c, 'essencial'))).toBe('Não cabe: a clínica tem 4 pessoas, e ele leva uma e não vende pessoas a mais');
    expect(dizPlano(c, plano(c, 'clinica'))).toBe('Até 3 pessoas, o de hoje');
    expect(dizPlano(conta({ planos: [P('x', 'X', 100, 2, 4400)] }), P('x', 'X', 100, 2, 4400))).toBe('Até 2 pessoas. Com 2 pessoas a mais, a equipe cabe');
  });
  it('o plano parou de vender: quem já comprou fica com as que tem, ou tira', () => {
    const c = conta({ planos: [P('clinica', 'Clínica', 22200, 4, null), P('rede', 'Rede', 33300, 10, null)] });
    expect([maximo(c, plano(c, 'clinica')), maximo(c, plano(c, 'rede'))]).toEqual([1, 0]);
    expect(precisa(c, plano(c, 'clinica'))).toBe(1);
    expect(precisa(c, plano(c, 'clinica'), 5)).toBeNull();
  });
  it('plano sem limite não vende pessoa a mais', () => {
    expect(vende(conta(), P('x', 'X', 100, null, 4400))).toBe(false);
    expect(precisa(conta(), P('x', 'X', 100, null, null))).toBe(0);
  });
});
describe('por onde a janela começa', () => {
  it('como a clínica está, e sem nada para pagar', () => {
    const c = conta();
    expect(comeca(c, false)).toEqual({ plano: 'clinica', a_mais: 1 });
    expect(nadaMuda(c, comeca(c, false)!)).toBe(true);
    expect(aoEscolher(c, plano(c, 'rede'))).toEqual({ plano: 'rede', a_mais: 0 });
  });
  it('quem veio de um limite cheio já acha lugar para mais uma pessoa', () => {
    expect(comeca(conta(), true)).toEqual({ plano: 'clinica', a_mais: 2 });
    // Folga comprada não se perde por ter chegado daqui.
    expect(comeca(conta({ pessoas: 3, a_mais: { tem: 3, ate: 3 } }), true)).toEqual({ plano: 'clinica', a_mais: 3 });
    const semVenda = conta({ pessoas: 1, a_mais: { tem: 0, ate: 1 }, plano: { id: 'essencial', nome: 'Essencial' } });
    expect(comeca(semVenda, true)).toEqual({ plano: 'clinica', a_mais: 0 });
  });
  it('equipe que não cabe em nenhum vai falar com gente', () => {
    expect(comeca(conta({ plano: { id: 'antigo', nome: 'Antigo' }, planos: [P('essencial', 'Essencial', 11100, 1, null)] }), false)).toBeNull();
  });
});
describe('a conta antes do botão', () => {
  const linhas = (x: Partial<ContaDaTroca>): string => limpo(linhasDa(troca(x), conta()).map((l) => `${l.t}: ${l.v}. ${l.s}`).join('\n'));
  it('subir cobra já, e o botão diz quanto', () => {
    expect(limpo(noBotao(troca()))).toBe('Pagar R$ 55 e mudar');
    const t = linhas({});
    expect(t).toContain('Sai do cartão agora: R$ 55. Só a diferença dos dias até a próxima cobrança. Cartão com final 4242.');
    expect(t).toContain('Fica por mês: R$ 333. A próxima cobrança é em 12 de janeiro.');
    expect(t).toContain('Cabem: Até 10 pessoas.');
    expect(t).toContain('Vale: Agora mesmo. Assim que o pagamento passar.');
  });
  it('descer não cobra, e diz o dia', () => {
    const x = { agora: 0, quando: '2027-01-12', por_mes: 11100, cheio: 11100, ate: 1 };
    expect(noBotao(troca(x))).toBe('Mudar em 12 de janeiro');
    expect(linhas(x)).toContain('Sai do cartão agora: Nada.');
    expect(linhas(x)).toContain('Vale: A partir de 12 de janeiro. Até lá, só o convite novo já segue o limite menor. Dá para desistir.');
  });
  it('nos dias grátis muda na hora, sem falar em pagar', () => {
    expect(noBotao(troca({ agora: 0 }))).toBe('Mudar agora');
    expect(linhas({ agora: 0 })).not.toContain('pagamento');
  });
  it('com desconto, diz até quando e quanto fica depois', () => {
    expect(linhas({ por_mes: 22200, desconto_ate: '2027-03-31' })).toContain('Com desconto até 31/03/2027. Depois, R$ 333.');
    expect(linhas({ a_mais: 2 })).toContain('Já com 2 pessoas a mais.');
  });
});
describe('o que o plano novo não leva', () => {
  const m = (id: string, nome: string, x: Partial<Modulo> = {}): Modulo => ({ id, nome, grupo: 'dinheiro', texto: '', padrao: 'ligado', depende: null, estado: 'ligado', cargos: [], usuarios: [], porcentagem: 100, versao: 1, fora: null, ...x }) as Modulo;
  it('só o que a clínica alcança hoje, com o que está em uso na frente', () => {
    const c = conta({ planos: [P('essencial', 'Essencial', 11100, 1, null, ['repasses', 'margem', 'api', 'estoque']), P('clinica', 'Clínica', 22200, 4, 4400, ['api'])] });
    const v = [m('margem', 'Margem', { estado: 'desligado' }), m('repasses', 'Repasses'), m('api', 'Outros sistemas'), m('estoque', 'Estoque', { fora: 'plano' }), m('agenda', 'Agenda')];
    expect(perde(c, 'essencial', v)).toEqual(['Repasses', 'Margem']);
    expect(perde(c, 'clinica', v)).toEqual([]);
  });
  it('sem saber, não finge que está tudo igual', () => {
    expect(perde(conta(), 'essencial', null)).toBeNull();
    expect(perde(conta(), 'rede', null)).toEqual([]);
    const { fora: _, ...sem } = P('x', 'X', 1, 1, null);
    expect(perde(conta({ planos: [sem] }), 'x', [])).toBeNull();
  });
});
it('a troca marcada diz o que vai mudar e quando', () => {
  const t = { plano: { id: 'essencial', nome: 'Essencial' }, a_mais: 0, valor: 11100, em: '2027-01-12', ate: 1 };
  const diz = (x: object): string => limpo(Object.values(dizTroca({ ...t, ...x }, conta())).join(' '));
  expect(diz({})).toBe('Em 12 de janeiro, o plano passa a ser Essencial. R$ 111 por mês. Uma pessoa. Convite novo já segue o limite menor. O resto só muda no dia.');
  expect(diz({ a_mais: 1, ate: 2 })).toBe('Em 12 de janeiro, o plano passa a ser Essencial, com 1 pessoa a mais. R$ 111 por mês. Até 2 pessoas. Convite novo já segue o limite menor. O resto só muda no dia.');
  expect(diz({ plano: { id: 'clinica', nome: 'Clínica' }, ate: 3 })).toContain('Em 12 de janeiro, o plano fica sem pessoas a mais.');
});
it('a resposta que se perdeu no caminho se confere pelo que o servidor mostra', () => {
  expect(valeu(conta(), { plano: 'rede', a_mais: 0 })).toBe(false);
  expect(valeu(conta({ plano: { id: 'rede', nome: 'Rede' }, a_mais: { tem: 0, ate: 10 } }), { plano: 'rede', a_mais: 0 })).toBe(true);
  expect(valeu(conta({ troca: { plano: { id: 'essencial', nome: 'Essencial' }, a_mais: 0, valor: 11100, em: '2027-01-12', ate: 1 } }), { plano: 'essencial', a_mais: 0 })).toBe(true);
});
it('a frase do alto conta as pessoas a mais', () => {
  expect(limpo(situa(conta(), '2027-01-03', 'America/Sao_Paulo').frase)).toBe('Clínica com 1 pessoa a mais, R$ 222 por mês.');
  expect(Object.keys(ESTADOS)).toEqual(expect.arrayContaining(['trocando', 'mudando', 'cartaoruim', 'contavelha']));
});
describe('pedir a conta', () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());
  it('espera a mão parar e joga fora a resposta velha', async () => {
    const volta: Record<number, (v: string) => void> = {};
    const chegou: string[] = [], pediu: number[] = [];
    const u = ultima<number, string>((q) => { pediu.push(q); return new Promise((ok) => (volta[q] = ok)); }, (r) => chegou.push(r), () => {});
    u.pede(1);
    u.pede(2);
    await vi.advanceTimersByTimeAsync(400);
    expect(pediu).toEqual([2]);
    u.pede(3);
    await vi.advanceTimersByTimeAsync(400);
    volta[3]!('três');
    volta[2]!('dois');
    await vi.advanceTimersByTimeAsync(0);
    expect(chegou).toEqual(['três']);
  });
  it('corta o pedido de antes, e quem saiu da tela não ouve erro', async () => {
    const sinais: AbortSignal[] = [];
    const falha = vi.fn();
    const u = ultima<number, string>((_, s) => { sinais.push(s); return new Promise((_ok, nao) => s.addEventListener('abort', () => nao(new Error('cortado')))); }, () => {}, falha);
    u.pede(1, true);
    u.pede(2, true);
    expect(sinais.map((s) => s.aborted)).toEqual([true, false]);
    u.larga();
    await vi.advanceTimersByTimeAsync(0);
    expect(falha).not.toHaveBeenCalled();
  });
});
