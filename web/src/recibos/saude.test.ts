import { expect, it } from 'vitest';
import { jaVeioPago, avisa, comeco, ficouFora, oQueMudou, seMarca, type AvisoSaude, type Lancar } from './saude';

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
  expect(oQueMudou(x({ valor: 0 }), '2026-12-21')).toContain('tire a marca');
});
it('até fevereiro a lista ainda traz o ano passado, nunca antes de 2025', () => {
  expect(comeco('2027-02-28')).toBe('2026-01-01');
  expect(comeco('2027-03-01')).toBe('2027-01-01');
  expect(comeco('2025-01-10')).toBe('2025-01-01');
});
it('mudou depois de lançado: diz até quando a Receita cancela, e depois disso manda ao contador', () => {
  const m = x({ situacao: 'mudou', lancado: 200, lancado_em: '2026-12-11' });
  expect(oQueMudou(m, '2026-12-21')).toBe('O valor mudou depois de lançado. A Receita cancela em até dez dias da emissão: cancele lá até 21/12, lance este e marque de novo');
  const tarde = oQueMudou(m, '2026-12-22');
  expect(tarde).toContain('o prazo da Receita para cancelar foi até 21/12');
  expect(tarde).toContain('Fale com o contador');
  expect(tarde).not.toContain('cancele lá');
  expect(oQueMudou({ ...m, valor: 0 }, '2026-12-22')).toContain('Fale com o contador');
  expect(avisa(a({ mudou: 1 }))!.diz).toContain('dez dias');
});
it('o que veio pago de outro sistema fica fora da lista, e a tela diz', () => {
  expect(jaVeioPago({ quantos: 2, valor: 30_000 }).replace(/\u00a0/g, ' ')).toBe('2 pagamentos vieram de outro sistema já pagos, R$ 300, e não estão nesta lista. Se não foram lançados na Receita quando entraram, lance por lá.');
  expect(jaVeioPago({ quantos: 0, valor: 0 })).toBe('');
  expect(jaVeioPago(undefined)).toBe('');
});
it('o que ficou fora do arquivo sai dito com o motivo', () => {
  expect(ficouFora({ nome: '', texto: '', quantos: 1, soma: 1, restam: 3, itens: [], fora: [{ porque: 'mudou', quantos: 2 }] })).toBe('2 com valor que mudou depois de lançado, 3 para o próximo arquivo, que leva até mil');
  expect(ficouFora({ nome: '', texto: '', quantos: 1, soma: 1, restam: 0, itens: [], fora: [] })).toBe('');
});
