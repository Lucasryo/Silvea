import { expect, test } from 'vitest';
import { adivinha, contas, ficou, troco, type Balcao } from './chave';

test('a chave colada diz o que é', () => {
  const v: [string, string | null][] = [
    ['11.222.333/0001-81', 'cnpj'], ['contato@lumiar.exemplo', 'email'], ['529.982.247-25', 'cpf'], ['(11) 98888-0000', 'telefone'],
    ['11988880000', 'telefone'], ['+5511988880000', 'telefone'], ['1133330000', 'telefone'], ['123e4567-e12b-12d1-a456-426655440000', 'aleatoria'], ['12AB', null],
  ];
  for (const [t, q] of v) expect(adivinha(t), t).toBe(q);
});
test('o que foi feito vem antes do preço da tabela', () => {
  const b: Balcao = { paciente: { id: 'p', nome: 'Nair' }, tipo: 'Consulta', convenio: null, tem_pix: true, preco: 40_000, abertas: [], recebidas: [], feitos: [] };
  expect(contas(b).map((c) => [c.k, c.valor])).toEqual([['preco', 40_000]]);
  expect(contas({ ...b, feitos: [{ id: 'a', nome: 'Consulta', valor: 40_000 }, { id: 'b', nome: 'Infiltração', valor: 60_000 }] }).map((c) => [c.k, c.valor])).toEqual([['feitos', 100_000]]);
  expect(contas({ ...b, convenio: 'Cedro' })).toEqual([]);
});
test('troco só quando sobra', () => {
  expect([troco(40_000, 50_000), troco(40_000, 40_000), troco(40_000, null)]).toEqual([10_000, null, null]);
});
test('o que ainda está na clínica por esta visita', () => {
  const r = { descricao: 'Consulta', forma: 'pix' as const, quando: '2026-12-21T13:00:00Z' };
  const b: Balcao = {
    paciente: { id: 'p', nome: 'Nair' }, tipo: 'Consulta', convenio: null, tem_pix: true, preco: null, abertas: [], feitos: [],
    recebidas: [{ ...r, id: 'a', valor: 30_000, devolvido: 10_000, daqui: true }, { ...r, id: 'b', valor: 5_000, devolvido: 5_000, daqui: true }, { ...r, id: 'c', valor: 9_000, devolvido: 0, daqui: false }],
  };
  expect(ficou(b).map((x) => x.id)).toEqual(['a']);
});
