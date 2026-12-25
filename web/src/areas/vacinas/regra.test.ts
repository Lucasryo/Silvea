import { expect, it } from 'vitest';
import type { Dose, Prevencao } from '../tipos';
import { carteira, daVacina, junta, porVacina, proximaDose, type AChamar } from './regra';
const d = (vacina: string, aplicada_em: string, proxima_em: string | null): Dose => ({ id: aplicada_em + vacina, vacina, dose: null, aplicada_em, lote: null, fabricante: null, validade: null, local: null, por: null, fora: false, proxima_em, versao: 1 });
it('a dose nova atende a data que a antiga pedia', () => {
  const l = [d('Antirrábica', '2025-12-01', '2026-12-01'), d('antirrabica', '2026-11-30', '2027-11-30'), d('V10', '2026-12-01', '2026-12-22')];
  expect(porVacina(l).map((v) => [v.nome, v.doses.length, v.proxima])).toEqual([['V10', 1, '2026-12-22'], ['antirrabica', 2, '2027-11-30']]);
  expect(proximaDose(l)?.nome).toBe('V10');
  expect(proximaDose([d('V10', '2026-12-01', null)])).toBe(undefined);
});
const p = (tipo: Prevencao['tipo'], produto: string, dado_em: string, proxima_em: string | null): Prevencao => ({ id: dado_em + produto, paciente_id: 'a', tipo, produto, dado_em, peso_kg: null, proxima_em, por: null, em_casa: false, pode_apagar: false, versao: 1 });
it('vacina e prevenção andam na mesma carteira, e só a última de cada uma pede outra', () => {
  const c = carteira([d('V10', '2026-01-10', '2027-01-10')], [p('vermifugo', 'Drontal', '2026-06-01', '2026-12-01'), p('vermifugo', 'Milbemax', '2026-12-05', '2027-03-05'), p('outro', 'Coleira', '2026-08-01', '2026-12-28'), p('pulgas', 'Bravecto', '2026-12-01', null)]);
  expect(c.vence.map((x) => x.nome)).toEqual(['Coleira', 'V10', 'Vermífugo, Milbemax']);
  expect(c.dados.map((x) => x.em)).toEqual(['2026-12-05', '2026-12-01', '2026-08-01', '2026-06-01', '2026-01-10']);
});
it('duas listas por página viram uma, sem buraco no meio', () => {
  const x = (id: string, proxima_em: string): AChamar => ({ id, q: 'vacina', paciente: { id, nome: id }, telefone: null, o_que: '', proxima_em, mensagem: '' });
  const vac = { itens: [x('a', '2026-12-01'), x('b', '2026-12-20')], cursor: null };
  const prev = { itens: [x('c', '2026-12-05'), x('d', '2026-12-10')], cursor: 'mais' };
  expect(junta(vac, prev)).toEqual({ itens: [vac.itens[0], ...prev.itens], falta: 1 });
  expect(junta(vac, { ...prev, cursor: null }).itens.map((i) => i.id)).toEqual(['a', 'c', 'd', 'b']);
  expect(junta()).toEqual({ itens: [], falta: null });
});
it('sem o nome da vacina, a linha fica sem ele, e nunca escreve o vazio', () => {
  const v = { id: '1', paciente: { id: '2', nome: 'Teresa Nunes' }, telefone: null, vacina: 'Gripe', dose: 'Reforço', proxima_em: '2026-12-28', mensagem: '' };
  expect(daVacina(v).o_que).toBe('Gripe, reforço');
  expect(daVacina({ ...v, vacina: null, dose: null }).o_que).toBeNull();
});
