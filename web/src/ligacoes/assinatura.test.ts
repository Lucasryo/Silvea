import { describe, expect, it } from 'vitest';
import { ESTADOS } from '../../falso/assinatura.mjs';
import { documentoCerto } from '../notas/regra';
import { andamento, cupomParado, diaDoAumento, escolhe, faltaNaNota, nuncaPagou, oCupom, oQuePaga, planoDeSaida, porQuanto, porQueNao, recadoDe, respondeu, situa, voltaA, VOLTAS, voltouParte, type Assinatura, type Cobranca, type Conta, type PedidoDeVolta } from './assinatura';

const HOJE = '2027-01-03', FUSO = 'America/Sao_Paulo';
const assina = (x: Partial<Assinatura>): Assinatura => ({ situacao: 'ativa', plano: { id: 'clinica', nome: 'Clínica' }, valor: 22200, como: 'cartao', final: '4242', cobra_em: null, pago_ate: null, cancela_em: null, atrasada_desde: null, leitura_em: null, versao: 1, ...x });
const conta = (x: Partial<Conta> = {}): Conta => ({
  ligada: true, so_leitura: false, teste: null, plano: { id: 'clinica', nome: 'Clínica' }, pessoas: 6, assinatura: null, comeca_em: null, abertas: false, faturas: [], termos: { versao: '2026-12-30', partes: [] },
  planos: [{ id: 'essencial', nome: 'Essencial', valor: 11100, ate: 3, cabe: false }, { id: 'clinica', nome: 'Clínica', valor: 22200, ate: 15, cabe: true }, { id: 'rede', nome: 'Rede', valor: 33300, ate: null, cabe: true }], ...x,
});
const recusada: Cobranca = { id: 'f', valor: 22200, situacao: 'aberta', de: HOJE, ate: '2027-02-03', paga_em: null, ver: 'https://exemplo.com' };
const diz = (x: Partial<Conta>): string => { const d = situa(conta(x), HOJE, FUSO); return `${d.frase} ${d.resto}`.replaceAll('\u00a0', ' '); };

it('quem pediu de volta lê quando pediu, até quando vem a resposta e de quem é a vez', () => {
  const p = { id: 'x', em: '2027-01-02T12:00:00Z', ate: '2027-01-04T15:00:00Z', respondeu: false }, le = (x: Partial<PedidoDeVolta>, agora = '2027-01-03T12:00:00Z'): string => { const a = andamento({ ...p, ...x }, FUSO, agora); return `${a.forte} ${a.resto} [${a.botao}]`; };
  expect(le({})).toBe('Você pediu o dinheiro de volta em 2 de janeiro. Respondemos até 4 de janeiro. [Ver o pedido]');
  expect(le({}, '2027-01-05T12:00:00Z')).toContain('A resposta era até 4 de janeiro e está atrasada.');
  expect(le({ ate: null, respondeu: true })).toContain('A Silvea respondeu, e espera por você. [Ler a resposta]');
  expect(le({ ate: null })).toContain('Uma pessoa da Silvea está vendo.');
});

describe('a compra', () => {
  const certo = { documento: '529.982.247-25', nome: 'Sofia Lins', rua: 'Avenida Paulista', numero: '1000', bairro: 'Bela Vista', cep: '01310-100', cidade: 'São Paulo', uf: 'SP' };
  it('diz o primeiro dado que falta para a nota', () => {
    const falta = (x: Partial<Record<keyof typeof certo, string>>): string => faltaNaNota({ ...certo, ...x }, documentoCerto);
    expect(falta({})).toBe('');
    expect(falta({ documento: '529.982.247-24' })).toMatch(/CPF ou o CNPJ/);
    expect(falta({ numero: ' ' })).toMatch(/número/);
    expect(falta({ cep: '0131' })).toMatch(/CEP/);
    expect(falta({ uf: '' })).toMatch(/estado/);
    expect(faltaNaNota({}, documentoCerto)).not.toBe('');
  });
  it('avisa o aumento com os dois valores e o dia', () => {
    expect(diaDoAumento({ de: 11100, para: 22200, em: '2027-03-01' }).replaceAll('\u00a0', ' ')).toBe('A mensalidade passa de R$ 111 para R$ 222 na cobrança de 1º de março.');
  });
});

describe('a situação em uma frase', () => {
  it('conta o teste, o que passou do prazo e quem nunca teve', () => {
    expect(diz({ teste: { ate: '2027-01-13', dias: 10 } })).toMatch(/^Teste até 13 de janeiro\./);
    expect(diz({ teste: { ate: '2027-01-01', dias: -2 } })).toMatch(/^O teste terminou em 1º de janeiro\. Está tudo funcionando/);
    expect(diz({})).toMatch(/^Plano Clínica\./);
  });
  it('diz o valor e o dia de quem está em dia', () => {
    expect(diz({ assinatura: assina({ cobra_em: '2027-02-14' }) })).toBe('Clínica, R$ 222 por mês. Próxima cobrança em 14 de fevereiro.');
    expect(diz({ assinatura: assina({ situacao: 'marcada', cobra_em: '2027-01-14' }) })).toContain('A primeira cobrança é em 14 de janeiro.');
    expect(diz({ assinatura: assina({ cancela_em: '2027-02-14' }) })).toMatch(/^Cancelada, vale até 14 de fevereiro\./);
  });
  it('atraso não assusta, e a leitura marcada diz o dia da clínica', () => {
    expect(diz({ assinatura: assina({ situacao: 'atrasada', atrasada_desde: '2027-02-14' }) })).toMatch(/^O pagamento de 14 de fevereiro não passou\. Está tudo funcionando\./);
    // Três da manhã em São Paulo ainda é o mesmo dia; meia-noite e meia em UTC, não.
    expect(diz({ assinatura: assina({ situacao: 'atrasada', atrasada_desde: '2027-02-14', leitura_em: '2027-02-23T06:00:00Z' }) })).toContain('só para leitura em 23 de fevereiro');
    expect(diz({ assinatura: assina({ situacao: 'atrasada', leitura_em: '2027-02-23T00:30:00Z' }) })).toContain('só para leitura em 22 de fevereiro');
  });
  it('quem está só para leitura sabe que o pagamento solta, e quem já pagou é mandado falar com gente', () => {
    expect(diz({ so_leitura: true, assinatura: assina({ situacao: 'atrasada', atrasada_desde: '2027-02-14' }) })).toBe('Só para leitura. Falta o pagamento de 14 de fevereiro. Nada se perdeu. Depois que o pagamento entra, tudo volta sozinho.');
    expect(diz({ so_leitura: true })).toContain('tudo volta sozinho');
    expect(diz({ so_leitura: true, assinatura: assina({}) })).toContain('Fale com a Silvea');
  });
  it('o primeiro cartão que não passou tem a sua frase e não deixa pagar duas vezes', () => {
    const c = conta({ faturas: [recusada] });
    expect(diz({ faturas: [recusada] })).toMatch(/^O primeiro pagamento ainda não passou\. Dá para tentar de novo/);
    expect(escolhe(c)).toBe(false);
    expect(respondeu(c)).toBe(false);
    // Na renovação, a cobrança nasce aberta e passa sozinha em instantes: isso não é problema de ninguém.
    expect(diz({ assinatura: assina({ cobra_em: '2027-02-14' }), faturas: [recusada] })).toContain('Próxima cobrança em 14 de fevereiro');
  });
  it('nenhuma situação promete o que o servidor não disse, nem deixa buraco no texto', () => {
    for (const [nome, faz] of Object.entries(ESTADOS)) {
      const t = diz(faz(HOJE) as Partial<Conta>);
      expect(t, nome).not.toMatch(/undefined|null|NaN|[—–]/);
      if (!(faz(HOJE) as Partial<Conta>).assinatura) expect(t, nome).not.toMatch(/pagamento (foi|está) (feito|em dia)/i);
    }
  });
});
describe('o desconto', () => {
  const limpo = (t: string): string => t.replaceAll('\u00a0', ' ');
  const com = (vezes: number, do_cupom = true): Conta['planos'][number] => ({ id: 'clinica', nome: 'Clínica', valor: 11100, cheio: 22200, desconto: { vezes, do_cupom }, ate: 15, cabe: true });
  const VERAO = { codigo: 'VERAO', por_cento: 50, valor: null, meses: 3 };
  it('diz quantas cobranças saem com ele e quanto fica depois', () => {
    expect(limpo(porQuanto(com(3)))).toBe('As 3 primeiras cobranças saem por R$ 111. Depois, R$ 222 por mês.');
    expect(limpo(porQuanto(com(1)))).toBe('A primeira cobrança sai por R$ 111. Depois, R$ 222 por mês.');
    expect(porQuanto(conta().planos[1]!)).toBe('');
  });
  it('explica o cupom que não mexe no plano escolhido', () => {
    expect(limpo(oCupom({ ...VERAO, por_cento: null, valor: 5000, meses: 1 }))).toBe('R$ 50 a menos no primeiro mês');
    expect(cupomParado(conta({ cupom: VERAO }), com(3))).toBe('');
    expect(cupomParado(conta({ cupom: VERAO }), com(3, false))).toContain('não se somam');
    expect(cupomParado(conta({ cupom: VERAO }), conta().planos[1])).toBe('Neste plano ele não vale.');
    expect(cupomParado(conta(), conta().planos[1])).toBe('');
  });
  it('quem assina sabe quando o preço cheio volta; quem cancelou não ouve falar disso', () => {
    const volta = { valor: 22200, em: '2027-03-31' };
    expect(limpo(voltaA(assina({ volta })))).toBe('O desconto vai até 31/03/2027. Depois, R$ 222 por mês.');
    expect(voltaA(assina({ volta, cancela_em: '2027-02-14' }))).toBe('');
    expect(voltaA(assina({}))).toBe('');
  });
  it('a promessa de devolver só vale para quem ainda não pagou nada', () => {
    expect(nuncaPagou(conta())).toBe(true);
    expect(nuncaPagou(conta({ faturas: [recusada] }))).toBe(true);
    expect(nuncaPagou(conta({ faturas: [{ ...recusada, situacao: 'paga' }] }))).toBe(false);
  });
});
it('quem paga para entrar lê que falta o pagamento, e não que está só para leitura', () => {
  const porta = { a_pagar: true, so_leitura: true };
  expect(diz(porta)).toBe('Falta só o pagamento. A clínica já está montada, e abre assim que ele entrar.');
  expect(diz({ ...porta, faturas: [recusada] })).toMatch(/^O pagamento não passou\. .*a clínica abre\.$/);
  expect(escolhe(conta(porta))).toBe(true);
  expect(diz({ ...porta, assinatura: assina({}) })).toContain('Fale com a Silvea');
});
describe('a escolha do plano', () => {
  it('traz o de hoje marcado, ou o primeiro em que a equipe cabe', () => {
    expect(planoDeSaida(conta())).toBe('clinica');
    expect(planoDeSaida(conta({ plano: { id: 'essencial', nome: 'Essencial' } }))).toBe('clinica');
    expect(planoDeSaida(conta({ planos: [conta().planos[0]!] }))).toBeNull();
    // O painel escolhe a ordem do site, e o maior pode vir primeiro: quem não cabe no dele não sai marcado no mais caro.
    expect(planoDeSaida(conta({ plano: { id: 'essencial', nome: 'Essencial' }, planos: conta().planos.toReversed() }))).toBe('clinica');
    expect(porQueNao(conta().planos[0]!, 6)).toBe('Não cabe: a clínica tem 6 pessoas, e ele leva até 3');
  });
  it('vale o último que a pessoa marcou, e o preço dele está à vista antes de pagar', () => {
    const [pequeno, outro] = conta().planos.map((p) => ({ ...p, cabe: true }));
    const dois = { planos: [pequeno!, outro!], plano: { id: outro!.id, nome: outro!.nome } };
    expect(planoDeSaida(conta(dois))).toBe(outro!.id);
    // Foi ao pagamento com o menor, desistiu e voltou: o da venda não volta sozinho.
    expect(planoDeSaida(conta({ ...dois, marcado: pequeno!.id }))).toBe(pequeno!.id);
    expect(planoDeSaida(conta({ ...dois, marcado: pequeno!.id }), outro!.id)).toBe(outro!.id);
    expect(planoDeSaida(conta({ ...dois, marcado: 'sumiu' }), 'sumiu')).toBe(outro!.id);
    expect(oQuePaga({ ...pequeno!, nome: 'Menor', valor: 12300, desconto: null }).replace(/\s/g, ' ')).toBe('Plano Menor, R$ 123 por mês');
    expect(oQuePaga({ ...pequeno!, valor: 100, cheio: 200, desconto: { vezes: 2, do_cupom: true } })).toContain('na primeira cobrança');
  });
  it('a cobrança que voltou em parte diz quanto', () => {
    const f: Cobranca = { ...recusada, situacao: 'paga', devolvido: 4000 };
    expect(voltouParte(f).replace(/\s/g, ' ')).toBe('R$ 40 devolvidos');
    expect([voltouParte({ ...f, devolvido: null }), voltouParte({ ...f, situacao: 'devolvida' })]).toEqual(['', '']);
  });
  it('quem cancelou e terminou escolhe de novo; quem assina, não', () => {
    expect(escolhe(conta({ assinatura: assina({ situacao: 'cancelada' }) }))).toBe(true);
    expect(escolhe(conta({ assinatura: assina({}) }))).toBe(false);
    expect(escolhe(conta({ ligada: false }))).toBe(false);
  });
});
it('confere por perto de um minuto, dentro do que o servidor deixa', () => {
  const s = VOLTAS.reduce((a, b) => a + b, 0);
  expect(s).toBeGreaterThan(45);
  expect(s).toBeLessThan(75);
  expect(VOLTAS.length).toBeLessThan(20);
});
describe('o recado no alto', () => {
  const no = (x: Partial<Assinatura>): ReturnType<typeof recadoDe> => recadoDe(assina(x), FUSO);
  it('só aparece quando há o que resolver', () => {
    expect(recadoDe(null, FUSO)).toBeNull();
    expect(no({})).toBeNull();
    expect(no({ situacao: 'marcada' })).toBeNull();
    expect(no({ situacao: 'atrasada' })).toMatchObject({ forte: 'O pagamento não passou.', texto: 'Está tudo funcionando.', botao: 'Resolver', some: true });
  });
  it('com a leitura marcada, diz o dia e fica à vista', () => {
    expect(no({ situacao: 'atrasada', leitura_em: '2027-02-23T06:00:00Z' })).toMatchObject({ some: false, texto: expect.stringContaining('23 de fevereiro') });
    expect(no({ situacao: 'cancelada' })?.botao).toBe('Assinar de novo');
  });
});
