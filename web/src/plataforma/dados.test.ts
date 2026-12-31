import { expect, it } from 'vitest';
import type { ClinicaDaPlataforma } from '../gestao/tipos';
import { cabem, conta, convite, ficouCom, pior, precoReal, saude, slugDe, usou } from './dados';

const agora = Date.parse('2026-12-21T13:20:00Z');
const c = (m: Partial<ClinicaDaPlataforma>): ClinicaDaPlataforma => ({ usada_em: '2026-12-21T12:00:00Z', situacao: 'ativa', desde: '2026-10-01', aviso: null, usuarios: 4, ...m }) as ClinicaDaPlataforma;
it('a saúde diz o motivo mais grave', () => {
  expect(saude(c({}), 10, agora)).toEqual({ nivel: 'bem', t: 'Vai bem' });
  expect(saude(c({ usada_em: '2026-12-14T12:00:00Z', usuarios: 10 }), 10, agora)).toEqual({ nivel: 'mal', t: 'Ninguém entra há 7 dias' });
  expect(saude(c({ usuarios: 10 }), 10, agora).nivel).toBe('olhar');
  expect(saude(c({ usuarios: 10 }), null, agora).nivel).toBe('bem');
  expect(saude(c({ usada_em: null, situacao: 'implantacao', desde: '2026-12-16' }), 5, agora)).toEqual({ nivel: 'olhar', t: 'Convite sem uso há 5 dias' });
  expect(saude(c({ usada_em: null, situacao: 'implantacao', desde: '2026-12-21' }), 5, agora)).toEqual({ nivel: 'bem', t: 'Convite enviado' });
  expect(saude(c({ situacao: 'atencao', aviso: 'Cobrança recusada' }), 5, agora)).toEqual({ nivel: 'mal', t: 'Cobrança recusada' });
  expect(saude(c({ situacao: 'suspensa' }), 5, agora).nivel).toBe('fora');
});
it('cabem as do plano e as que a clínica comprou a mais', () => {
  // O combinado só com ela vence a conta do plano, e sem limite combinado também vale.
  expect([cabem({ a_mais: 2, cabem: 12 }, 3), cabem({ cabem: null }, 3)]).toEqual([12, null]);
  expect([cabem({ a_mais: 2 }, 3), cabem({}, 3), cabem({ a_mais: 2 }, null), cabem({ a_mais: 2 }, undefined)]).toEqual([5, 3, null, null]);
});
it('plano de uma pessoa só vive cheio, e isso não é aviso', () => {
  expect(saude(c({ usuarios: 1 }), 1, agora)).toEqual({ nivel: 'bem', t: 'Vai bem' });
  expect(saude(c({ usuarios: 1 }), 3, agora).t).toBe('Só uma pessoa usa');
});
it('quem está pior vem primeiro, e quem saiu fica no fim', () => {
  const v = (['fora', 'bem', 'mal', 'olhar'] as const).map((nivel) => ({ nivel, t: '' })).sort(pior);
  expect(v.map((x) => x.nivel)).toEqual(['mal', 'olhar', 'bem', 'fora']);
});
it('o último uso se lê como se fala', () => {
  expect(usou({ usada_em: null }, agora)).toBe('Ninguém entrou');
  expect(usou({ usada_em: '2026-12-21T12:00:00Z' }, agora)).toBe('Hoje');
  expect(usou({ usada_em: '2026-12-15T12:00:00Z' }, agora)).toBe('Há 6 dias');
});
it('o endereço nasce do nome', () => {
  expect(slugDe('Clínica Ipê Sul')).toBe('ipe-sul');
  expect(slugDe('  Olhos & Cia. ')).toBe('olhos-cia');
  expect(slugDe('Clínica')).toBe('clinica');
});
it('o convite leva endereço, e-mail e senha, sem travessão', () => {
  const t = convite({ nome: 'Ipê', responsavel: 'Sofia Lins', endereco: 'https://ipe.exemplo', email: 'sofia@ipe.exemplo', senha: 'ab12-cd34' });
  for (const x of ['Sofia, ', 'https://ipe.exemplo', 'sofia@ipe.exemplo', 'ab12-cd34']) expect(t).toContain(x);
  expect(t).not.toMatch(/[—–]/);
});
it('a troca de tipo se lê como se fala', () => {
  const r = (detalhe: Record<string, unknown>) => conta({ id: '1', quando: '', acao: 'mudou_areas', quem: '', clinica: null, detalhe }, []);
  expect(r({ de: ['medica'], para: ['nutricao'], jeito_de: 'equipe', jeito: 'equipe' })).toBe('trocou o sistema de clínica médica para nutrição');
  expect(r({ de: ['nutricao'], para: ['nutricao'], jeito_de: 'equipe', jeito: 'sozinho' })).toBe('disse que ela trabalha sozinha, sem recepção');
  expect(r({ de: ['medica'], para: ['medica'], jeito_de: 'equipe', jeito: 'equipe' })).toBe('confirmou o sistema de clínica médica');
});
it('o histórico diz só o que mudou', () => {
  const r = (acao: string, detalhe: Record<string, unknown>) => ({ id: '1', quando: '', acao, quem: '', clinica: null, detalhe });
  const planos = [{ id: 'a', nome: 'Um', preco: 1, usuarios_ate: 1, pessoa_a_mais: null, fora: [], versao: 1, no_site: true, ordem: 1, destaque: false, para: null, resolve: null }, { id: 'b', nome: 'Dois', preco: 1, usuarios_ate: 9, pessoa_a_mais: null, fora: [], versao: 1, no_site: true, ordem: 1, destaque: false, para: null, resolve: null }];
  expect(conta(r('mudou_contrato', { de: { plano: 'a', situacao: 'ativa', passo: 5 }, para: { plano: 'b', situacao: 'ativa', passo: 5 } }), planos)).toBe('trocou o plano Um por Dois');
  const b = { plano: 'a', situacao: 'implantacao', passo: 2, aviso: null };
  const m = (para: object): string => conta(r('mudou_contrato', { de: b, para: { ...b, ...para } }), planos);
  expect(m({ passo: 3 })).toBe('foi para o passo 3, dados do sistema antigo');
  expect(m({ passo: 5, situacao: 'ativa', plano: 'b' })).toBe('passou de chegando para ativa e trocou o plano Um por Dois');
  expect(m({})).toBe('mudou o cadastro');
});
it('o histórico conta o que mudou nos recursos, no plano e no dinheiro', () => {
  const planos = [{ id: 'a', nome: 'Um', preco: 1, usuarios_ate: 1, pessoa_a_mais: null, fora: [], versao: 1, no_site: true, ordem: 1, destaque: false, para: null, resolve: null }];
  const d = (acao: string, detalhe: Record<string, unknown>): string => conta({ id: '1', quando: '', acao, quem: '', clinica: null, detalhe }, planos);
  expect(d('mudou_recurso', { nome: 'Pix', motivo: 'defeito', para: { alcance: 'nenhuma', porcentagem: 0 } })).toBe('parou Pix em todas as clínicas: defeito');
  expect(d('mudou_recurso', { nome: 'Pix', motivo: null, para: { alcance: 'parte', porcentagem: 20 } })).toBe('liberou Pix para 20% das clínicas');
  expect(d('mudou_recurso_da_clinica', { nome: 'Margem', juntos: ['Estoque'], para: 'ligado', ate: '2027-01-05' })).toMatch(/^emprestou Margem e Estoque até /);
  expect(d('mudou_recurso_da_clinica', { nome: 'Margem', juntos: [], para: 'fora', ate: null })).toBe('tirou Margem');
  expect(d('marcou_mensalidade', { mes: '2026-12-01', situacao: 'perdoada', valor: 100, como: null })).toBe('perdoou a mensalidade de dezembro');
  expect(d('mudou_plano', { nome: 'Um', criou: false, preco: { de: 100, para: 100 }, ate: { de: 3, para: null }, site: true, saiu: [], entrou: [] })).toBe('mudou o plano Um: de até 3 pessoas para sem limite de pessoas e o que o site diz dele');
  expect(d('mudou_dados', { quais: ['cnpj', 'email'] })).toBe('mudou os dados da Silvea no site: CNPJ e e-mail');
  expect(ficouCom({ limites: { pessoas: 5, ia_mes: null }, leva: ['Estoque'], leva_ids: [], valor: true })).toBe('até 5 pessoas, ajudas da IA sem limite, Estoque e o preço de antes');
  expect(d('mudou_planos_do_site', { de: ['Um'], para: ['Dois', 'Um'], destaque: 'Um' })).toBe('deixou no site Dois e Um, com o Um em destaque');
  expect(d('mudou_plano', { nome: 'Um', criou: false, preco: { de: 100, para: 100 }, saiu: ['Estoque'], entrou: [] })).toBe('mudou o plano Um: perdeu Estoque');
});
it('a mensalidade da lista já vem com o desconto, como na Receita', () => {
  const planos = [{ id: 'p', preco: 10_000 }] as Parameters<typeof precoReal>[1];
  const plano = { id: 'p', nome: 'P' };
  const desconto = { valor: 3_000, ate: null, motivo: 'x' };
  expect(precoReal({ plano, a_mais_valor: 0, valor: null, desconto: null }, planos)).toBe(10_000);
  expect(precoReal({ plano, a_mais_valor: 0, valor: null, desconto }, planos)).toBe(7_000);
  expect(precoReal({ plano, a_mais_valor: 0, valor: 8_000, desconto }, planos)).toBe(5_000);
  expect(precoReal({ plano, a_mais_valor: 0, valor: 1_000, desconto }, planos)).toBe(0);
  // As pessoas a mais têm o preço do dia da compra, e somam no preço do plano e no combinado.
  expect(precoReal({ plano, valor: null, desconto, a_mais_valor: 4_000 }, planos)).toBe(11_000);
  expect(precoReal({ plano, valor: 8_000, desconto: null, a_mais_valor: 4_000 }, planos)).toBe(12_000);
});
