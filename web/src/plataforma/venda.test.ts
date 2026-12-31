import { describe, expect, it } from 'vitest';
import { WHATSAPP } from '../vitrine/contato';
import { TELAS, telaDe, INICIO } from './menu';
import { confere, oQueVale, emOrdem, parada, resume, type DoSite, type Venda } from './venda';

const v = (x: Partial<Venda> = {}): Venda => ({
  porta: { porta: 'aberta', teste_dias: 0, plano: 'essencial' },
  planos: [{ id: 'essencial', nome: 'Essencial', preco: 11100, pessoas: 1, pessoa_a_mais: 2200 }, { id: 'rede', nome: 'Rede', preco: 33300, pessoas: null, pessoa_a_mais: null }],
  cobranca: { ligada: true, teste: false, usada_em: new Date().toISOString(), erro: null }, email: { ligado: true, usado_em: null, erro: null, esperando: 0 }, falhando: [], ...x,
});
const site: DoSite = { conversa: '5500900000000', empresa: { cnpj: 'x' } };
const um = (x: Venda, id: string, s = site) => confere(x, s).find((l) => l.id === id)!;

describe('está tudo pronto para vender?', () => {
  it('tudo certo é dito numa frase só', () => {
    expect(resume(confere(v(), site))).toMatchObject({ t: 'Está tudo pronto para vender.', tom: 'certo' });
    expect(parada(v(), site)).toBeUndefined();
  });
  it('o que impede a compra vem primeiro, com o botão que resolve', () => {
    const x = v({ cobranca: null, planos: [{ ...v().planos[0]!, preco: 0 }] });
    const l = emOrdem(confere(x, { conversa: '', empresa: { cnpj: null, email: null } }));
    expect(l.slice(0, 2).map((a) => [a.id, a.tom, a.ir?.h])).toEqual([['preco', 'para', 'planos'], ['cobranca', 'para', 'provedores']]);
    expect(resume(l).s).toBe('2 coisas impedem a compra pelo site.');
    expect(l.find((a) => a.id === 'empresa')!.s).toBe('Os termos e a privacidade estão sem o CNPJ e o e-mail.');
    expect(parada(x, site)?.id).toBe('preco');
  });
  it('a falta de permissão na chave aparece com o que fazer', () => {
    const l = um(v({ cobranca: { ...v().cobranca!, erro: 'a chave não serve: falta permissão nela em Products' } }), 'responde');
    expect(l.tom).toBe('para');
    expect(l.t).toBe('Falta permissão na chave do Stripe');
    expect(um(v({ cobranca: { ...v().cobranca!, erro: 'o Stripe demorou a responder' } }), 'responde').tom).toBe('olha');
    expect(um(v({ cobranca: { ...v().cobranca!, teste: true } }), 'cobranca').tom).toBe('para');
  });
  it('porta fechada é escolha: não chama ninguém, e a conferência diz', () => {
    const x = v({ porta: { porta: 'fechada', teste_dias: 0, plano: 'essencial' }, cobranca: null });
    expect(parada(x, site)).toBeUndefined();
    expect(um(x, 'porta').s).toContain('convite');
  });
  it('plano sem limite não precisa do preço da pessoa a mais', () => {
    expect(um(v(), 'pessoa').tom).toBe('certo');
    expect(um(v({ planos: [{ ...v().planos[0]!, pessoa_a_mais: null }] }), 'pessoa').tom).toBe('olha');
  });
  it('o que o dono preencheu vale mais do que o que veio com o programa, e ganha botão', () => {
    const x = v({ dados: { cnpj: '00', razao_social: null, whatsapp: '5500911111111' } });
    expect(oQueVale(x)).toMatchObject({ conversa: '5500911111111', preenche: true, empresa: { cnpj: '00' } });
    expect(um(x, 'empresa', oQueVale(x)).ir?.h).toBe('site/dados');
    expect(oQueVale(v()).conversa).toBe(WHATSAPP);
    expect(um(v(), 'empresa', { ...oQueVale(v()), empresa: { cnpj: null } }).ir).toBeUndefined();
  });
  it('todo botão leva a uma tela que existe', () => {
    const l = [...confere(v(), site), ...confere(v({ porta: null, cobranca: null, email: null, planos: [{ ...v().planos[0]!, preco: 0, pessoa_a_mais: null }], falhando: [{ id: 'a', nome: 'Ipê', porque: null }] }), site)];
    for (const x of l) if (x.ir) expect(telaDe(x.ir.h) !== INICIO && TELAS.includes(telaDe(x.ir.h))).toBe(true);
  });
});
