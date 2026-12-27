import { expect, test } from 'vitest';
import { adivinha, contas, escolhe, ficou, igualDeHoje, PEDIDO, seFor, servemOsArquivos, troco, venceEm, type Balcao } from './chave';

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
test('o certificado do banco avisa um mês antes', () => {
  const agora = Date.parse('2026-12-21T13:00:00Z');
  expect(['2027-03-01T00:00:00Z', '2026-12-31T13:00:00Z', '2026-12-01T00:00:00Z', null].map((t) => venceEm(t, agora))).toEqual([null, 10, 0, null]);
});
test('só passa arquivo que pode ser certificado', () => {
  const a = (name: string, size = 2_000): { name: string; size: number } => ({ name, size });
  expect(servemOsArquivos([a('banco.crt'), a('banco.KEY')])).toBe('');
  expect(servemOsArquivos([a('a.pfx')])).toBe('');
  expect([[a('foto.png')], [a('a.pem'), a('b.pem'), a('c.pem'), a('d.pem')], [a('a.pfx', 90_000)]].every((v) => servemOsArquivos(v).length > 0)).toBe(true);
});
test('o pedido ao banco é só de leitura e não cita banco nenhum', () => {
  expect(PEDIDO).toContain('pix.read');
  expect(PEDIDO).toContain('cob.write');
  // Com esta se devolve dinheiro: nunca se pede.
  expect(PEDIDO).not.toMatch(/pix\.write/);
});
test('antes de dizer de quem é o Pix, a tela diz o que acontece', () => {
  const r = (v: number): string => `R$ ${v / 100}`;
  expect([seFor(20_000, 20_000, r), seFor(15_000, 20_000, r), seFor(25_000, 20_000, r)]).toEqual(['fecha a conta', 'faltam R$ 50', 'sobram R$ 50 de crédito']);
});

const casa: Balcao = { paciente: { id: 'p', nome: 'Nair' }, tipo: 'Consulta', convenio: null, tem_pix: true, preco: 40_000, abertas: [], recebidas: [], feitos: [] };
const parcela = (id: string, valor: number, vence_em: string): Balcao['abertas'][number] => ({ id, descricao: 'Plano', valor, vence_em, atrasado: false, parcela: 1, parcelas: 3, versao: 1, daqui: false });
test('o que já vem marcado soma o que o botão disse', () => {
  const l = contas({ ...casa, abertas: [parcela('a', 30_000, '2026-12-20'), parcela('b', 30_001, '2027-01-20')] });
  expect(escolhe(l, '2026-12-21', false)).toEqual(['preco', 'a', 'b']);
  // Pela ficha, a parcela que ainda vai vencer não vem marcada.
  expect(escolhe(l.slice(1), '2026-12-21', true)).toEqual(['a']);
  expect(escolhe(l.slice(2), '2026-12-21', true)).toEqual(['b']);
  expect(escolhe(l, '2026-12-21', false, { conta: 'b' })).toEqual(['b']);
  expect(escolhe(l, '2026-12-21', false, { valor: 30_000 })).toEqual(['a']);
  // Um valor que não é o de nenhuma conta paga da primeira em diante.
  expect(escolhe(l, '2026-12-21', false, { valor: 10_000 })).toEqual(['preco']);
  expect(escolhe(l, '2026-12-21', false, { valor: 50_000 })).toEqual(['preco', 'a']);
});
test('pagamento igual de hoje pede certeza, e o devolvido não conta', () => {
  const r = { id: 'r', descricao: 'Consulta', valor: 18_000, forma: 'pix' as const, quando: '2026-12-21T13:00:00Z', devolvido: 0, daqui: true };
  expect(igualDeHoje({ ...casa, recebidas: [r] }, 18_000)?.id).toBe('r');
  expect(igualDeHoje({ ...casa, recebidas: [r] }, 17_000)).toBeUndefined();
  expect(igualDeHoje({ ...casa, recebidas: [{ ...r, devolvido: 18_000 }] }, 18_000)).toBeUndefined();
});
