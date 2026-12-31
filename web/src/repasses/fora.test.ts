import { expect, it } from 'vitest';
import type { ForaDaConta, Repasse, SemRegra } from '../dinheiro/tipos';
import { contou, linha, resto, resumo, semRegra } from './fora';

const igor: ForaDaConta = { id: '1', dia: '2026-12-27', paciente: 'Igor Matos', servico: 'Procedimento', profissional: { id: 'd', nome: 'Dr. Davi Arantes', curto: 'Dr. Davi' }, valor: 60_000, porque: 'conta', convenio: null };
const sp = (t: string): string => t.replace(/\u00a0/g, ' ');

it('diz o nome, o valor e quem atendeu', () => {
  const l = linha(igor);
  expect(l.t).toBe('Procedimento de Igor Matos ficou fora da conta');
  expect(sp(l.diz)).toContain('R$ 600');
  expect(l.diz).toContain('com Dr. Davi');
});
it('convênio sem preço combinado diz isso, e aponta para Convênios', () => {
  const l = linha({ ...igor, porque: 'convenio', valor: null, convenio: 'Cedro Saúde' });
  expect(l.t).toContain('espera a conta de Cedro Saúde');
  expect(l.diz).toMatch(/^Sem preço combinado/);
  expect(l.diz).toContain('Convênios');
});
it('junta quando são dois ou mais, e cala com um só ou com servidor antigo', () => {
  expect(resumo(undefined)).toBeNull();
  expect(resumo({ n: 1, soma: 60_000, convenio: 3, itens: [igor] })).toBeNull();
  const r = resumo({ n: 12, soma: 420_000, convenio: 0, itens: [igor] })!;
  expect([r.t, r.botao]).toEqual(['12 atendimentos feitos ficaram fora da conta', 'Contar os 12']);
  expect(sp(r.diz)).toContain('R$ 4.200');
});
it('o mesmo serviço sem regra é uma linha só por pessoa, e um sozinho diz de quem é', () => {
  const s = (id: string, procedimento_id: string): SemRegra => ({ id, dia: '2026-12-10', paciente: 'Igor Matos', procedimento_id, procedimento: procedimento_id === 'eletro' ? 'Eletrocardiograma' : 'Consulta', convenio_id: null, valor: 20_000 });
  const r = { profissional: { id: 'p', nome: 'Paula Reis', curto: 'Enf. Paula' }, sem_regra: [s('1', 'eletro'), s('2', 'consulta'), s('3', 'eletro')] } as unknown as Repasse;
  const l = semRegra([r]);
  expect(l.map((x) => x.t)).toEqual(['Eletrocardiograma: 2 atendimentos sem regra', 'Consulta de Igor Matos está sem regra']);
  expect(sp(l[0]!.diz)).toContain('Somam R$ 400');
  expect(l[0]!.s.procedimento_id).toBe('eletro');
});
it('conta o que falta mostrar', () => {
  expect(resto({ n: 60, soma: 1, convenio: 2, itens: [] }, 50)).toBe(12);
  expect(resto(undefined, 0)).toBe(0);
  expect([contou(1), contou(3), contou(0)]).toEqual(['1 atendimento entrou na conta', '3 atendimentos entraram na conta', 'Nenhum entrou: confira o preço do serviço']);
});
