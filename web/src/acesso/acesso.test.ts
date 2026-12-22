import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import type { Registro } from '../gestao/tipos';
import { detalhes, frase, linhas, olhar, sujeito, tipo } from './historico';
import { alertas, DO_CARGO, efetivas, estado, noCargo, PERMS, senhaNova, vira, type Acesso } from './permissoes';

const bia: Acesso = { cargo: 'Recepcao', mais: [], menos: [] };
test('liga e desliga sempre em relação ao cargo', () => {
  const a = vira(bia, 'VerFinanceiro');
  expect([estado(a, 'VerFinanceiro'), a.mais]).toEqual(['mais', ['VerFinanceiro']]);
  expect(vira(a, 'VerFinanceiro')).toEqual(bia);
  const b = vira(bia, 'EditarAgenda');
  expect([estado(b, 'EditarAgenda'), efetivas(b).includes('EditarAgenda')]).toEqual(['menos', false]);
  // No cargo novo o que era a mais já é do cargo.
  expect(noCargo(vira(a, 'EditarAgenda'), 'Financeiro')).toEqual({ cargo: 'Financeiro', mais: [], menos: [] });
});
test('a lista é a mesma do servidor', () => {
  const rs = readFileSync(new URL('../../../servidor/crates/nucleo/src/permissao.rs', import.meta.url), 'utf8');
  const cargo = (n: string): string[] => [...rs.slice(rs.indexOf(`Self::${n} => Permissoes::de(`)).split(']')[0]!.matchAll(/P::(\w+)/g)].map((m) => m[1]!).sort();
  for (const c of ['Recepcao', 'Profissional', 'Enfermagem', 'Financeiro', 'Gerencia'] as const) expect([...DO_CARGO[c]].sort()).toEqual(cargo(c));
  const todas = [...rs.slice(rs.indexOf('permissoes! {')).split('}')[0]!.matchAll(/(\w+) = \d+/g)].map((m) => m[1]!).sort();
  expect(PERMS.map((p) => p.id).sort()).toEqual(todas);
});
test('avisa do que pede um segundo olhar', () => {
  expect(alertas(bia)).toEqual([]);
  expect(alertas(vira(vira(bia, 'EditarFinanceiro'), 'VerProntuario')).map((a) => a.id)).toEqual(['saude', 'caixa']);
});
test('a senha inicial dá para ditar', () => {
  expect(senhaNova(() => 0)).toBe('lago-lago-lago-100');
  expect(senhaNova()).toMatch(/^[a-z]+-[a-z]+-[a-z]+-\d{3}$/);
});
test('o registro vira frase', () => {
  expect(frase({ acao: 'leu_prontuario', alvo: 'paciente' })).toBe('abriu o prontuário');
  expect([sujeito({ acao: 'paciente_assinou', usuario: null }), frase({ acao: 'paciente_assinou', alvo: 'documento' })]).toEqual(['O paciente', 'assinou pelo celular']);
  expect(frase({ acao: 'mudou', alvo: 'regra' })).toBe('mudou uma regra');
  expect(frase({ acao: 'fez_algo_novo', alvo: 'x' })).toBe('fez algo novo');
  expect([tipo({ acao: 'entrou', alvo: 'usuario' }), tipo({ acao: 'leu_prontuario', alvo: 'paciente' }), tipo({ acao: 'mudou', alvo: 'compromisso' })]).toEqual(['acesso', 'saude', 'agenda']);
  expect(olhar({ acao: 'entrou', alvo: 'usuario', detalhe: null }, 180)).toBe('Fora do horário');
  expect(olhar({ acao: 'entrou', alvo: 'usuario', detalhe: null }, 600)).toBeNull();
  expect(detalhes({ aparelho: 'Chrome', paciente_id: 'x', aceita: true, para: { valor: 3 } })).toEqual([{ nome: 'Aparelho', valor: 'Chrome' }, { nome: 'Aceitou', valor: 'sim' }, { nome: 'Para', valor: 'valor 3' }]);
});

test('entradas seguidas viram uma linha com os nomes, e o resto continua à vista', () => {
  const r = (acao: string, nome: string): Registro => ({ id: `${acao}${nome}`, quando: '2026-12-21T12:00:00Z', acao, alvo: 'usuario', alvo_id: null, detalhe: {}, usuario: { id: nome, nome } }) as unknown as Registro;
  const l = linhas([r('entrou', 'Bia'), r('entrou', 'Paula'), r('entrou', 'Bia'), r('saiu', 'Bia'), r('entrou', 'Nico')], () => 'd');
  expect(l.map((x) => [x.quem, x.n])).toEqual([['Bia e Paula', 3], ['Bia', 1], ['Nico', 1]]);
});
