// @vitest-environment happy-dom
import { expect, it } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import { brancos, juntos, copiaveis, lugarDe, outra, proximo, type Campo, type Guia } from './guia';

const c = (n: string, valor: string, falta = false): Campo => ({ n, nome: `Campo ${n}`, valor, tam: 20, onde: 'guia', falta, confira: false, mudou: false, muda: true });
const g = (id: string, x: Partial<Guia> = {}): Guia => ({
  id, numero: id, versao: 1, consulta: true, convenio_id: 'v', convenio: 'Convênio Exemplo', producao_id: id, compromisso_id: null, paciente_id: `p${id}`, paciente: `Pessoa ${id}`,
  profissional_id: 'm', profissional: 'Dra. Exemplo', servico: 'Consulta', dia: '2026-12-21', valor: 21_000, entregue: false, digitada_em: null, digitada_por: null, faltam: [], secoes: [], ...x,
});

it('copiar anda na ordem da guia, pula o vazio, dá a volta e acaba', () => {
  const x = g('1', { secoes: [{ titulo: '', linhas: [[c('2', '71'), c('1', '123456'), c('3', '')]] }, { titulo: 'Beneficiário', linhas: [[c('4', '000')]] }] });
  const l = copiaveis(x);
  expect(l.map((y) => y.n)).toEqual(['1', '2', '4']);
  expect(proximo(l, new Set(), null)).toBe('1');
  expect(proximo(l, new Set(['1']), '1')).toBe('2');
  // Começou pelo meio: depois do último, volta ao que ficou.
  expect(proximo(l, new Set(['1', '4']), '4')).toBe('2');
  expect(proximo(l, new Set(['2', '1', '4']), '4')).toBeNull();
});
it('depois de digitar uma, vem a próxima que falta', () => {
  const l = [g('1', { digitada_em: 'x' }), g('2'), g('3')];
  expect(outra(l, '2')?.id).toBe('3');
  expect(outra(l, '3')?.id).toBe('2');
  expect(outra([g('1')], '1')).toBeNull();
});
it('o mesmo branco em muitas guias é um conserto só, e o da pessoa é de cada uma', () => {
  const ans = { nome: 'Registro ANS', onde: 'convenio' as const }, carteira = { nome: 'Número da carteira', onde: 'paciente' as const };
  const b = brancos([g('1', { faltam: [carteira, ans] }), g('2', { faltam: [ans] }), g('3', { faltam: [carteira] })]);
  expect(b.map((x) => [x.nome, x.guias.length])).toEqual([['Registro ANS', 2], ['Número da carteira', 1], ['Número da carteira', 1]]);
  const codigo = { nome: 'Código na operadora', onde: 'convenio' as const };
  expect(juntos(brancos([g('1', { faltam: [ans, codigo] }), g('2', { faltam: [ans, codigo] })])).map((x) => x.nome)).toEqual(['Registro ANS e Código na operadora']);
  const tipo = { nome: 'Tipo de atendimento', onde: 'servico' as const }, tuss = { nome: 'Código do procedimento', onde: 'servico' as const };
  expect(juntos(brancos([g('1', { faltam: [tuss] }), g('2', { faltam: [tuss, tipo] }), g('3', { faltam: [tipo] })])).map((x) => [x.nome, x.guias.length])).toEqual([['Código do procedimento e Tipo de atendimento', 3]]);
});
it('o caminho do conserto só aparece para quem pode abrir', () => {
  const um = { convenio_id: 'v', paciente_id: 'p' };
  sessao.eu = { permissoes: ['ReceberNoBalcao', 'EditarPaciente'], modulos: [] } as unknown as Eu;
  expect([lugarDe('convenio', um), lugarDe('paciente', um)?.vai]).toEqual([null, '/pacientes/p']);
  sessao.eu = { permissoes: ['ConfigurarFaturamento', 'VerFaturamento'], modulos: [] } as unknown as Eu;
  expect(lugarDe('servico', um)?.vai).toBe('/convenios/v/regras?guia=1');
  sessao.eu = null;
});
