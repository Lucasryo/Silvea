import { expect, it } from 'vitest';
import { avisa, comeco, oQueMudou, seMarca, type AvisoSaude, type Lancar } from './saude';

const a = (x: Partial<AvisoSaude>): AvisoSaude => ({ usa: true, falta: 0, valor: 0, mudou: 0, ate: null, do_ano_passado: 0, ...x });
const x = (v: Partial<Lancar>): Lancar => ({ lancamento_id: 'a', profissional_id: null, profissional: null, dia: '2026-12-21', paciente_id: 'p', paciente: 'Nair', paciente_cpf: null, pagador: 'Nair', pagador_cpf: null, outro_paga: false, o_que: 'Consulta', valor: 100, marca_id: null, lancado: null, lancado_em: null, situacao: 'falta', falta: [], ate: '2027-02-28', ...v });

it('quem tem CNPJ, e quem está em dia, não vê aviso', () => {
  expect(avisa(null)).toBeNull();
  expect(avisa(a({ usa: false, falta: 3 }))).toBeNull();
  expect(avisa(a({}))).toBeNull();
});
it('diz quantos faltam, e que a Silvea não lança', () => {
  const d = avisa(a({ falta: 3, ate: '2027-02-28' }))!;
  expect(d.t).toBe('Falta lançar 3 no Receita Saúde');
  expect(d.diz).toContain('A Silvea não lança na Receita');
});
it('o do ano passado diz até quando', () => {
  expect(avisa(a({ falta: 3, ate: '2027-02-28', do_ano_passado: 3 }))!.diz).toMatch(/^Do ano passado, até 28\/02$/);
  expect(avisa(a({ falta: 5, ate: '2027-02-28', do_ano_passado: 3 }))!.diz).toMatch(/^3 do ano passado, até/);
});
it('só o que mudou também avisa', () => expect(avisa(a({ mudou: 1 }))!.t).toBe('1 lançamento mudou depois do Receita Saúde'));
it('o que voltou inteiro não se lança: tira-se a marca', () => {
  expect(seMarca(x({}))).toBe(true);
  expect(seMarca(x({ situacao: 'lancado' }))).toBe(false);
  expect(seMarca(x({ situacao: 'mudou', valor: 0 }))).toBe(false);
  expect(oQueMudou(x({ valor: 0 }))).toContain('tire a marca');
});
it('até fevereiro a lista ainda traz o ano passado, nunca antes de 2025', () => {
  expect(comeco('2027-02-28')).toBe('2026-01-01');
  expect(comeco('2027-03-01')).toBe('2027-01-01');
  expect(comeco('2025-01-10')).toBe('2025-01-01');
});
