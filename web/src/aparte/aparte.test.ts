import { expect, test } from 'vitest';
import { A_MAO, corpo, falta, mostra, procura, type AParte, type Servico } from './regra';

const s = (nome: string, na_agenda = false): Servico => ({ id: nome, nome, preco: 12_345, na_agenda });
const visita: AParte = { convenio: null, quem: null, servicos: [], feitos: [] };

test('o que se cobra à parte está à mão, e o que tem hora marcada só aparece procurando', () => {
  const l = [s('Consulta', true), s('Curativo'), s('Exame teste')];
  expect(mostra(l, '').map((x) => x.nome)).toEqual(['Curativo', 'Exame teste']);
  expect(procura(l)).toBe(true);
  expect(procura(l.slice(1))).toBe(false);
  expect(mostra(l, 'consul').map((x) => x.nome)).toEqual(['Consulta']);
});
test('procurar não liga para acento, e o que começa igual vem antes', () => {
  const l = [s('Raio X do tórax'), s('Tórax, exame', true), s('Tórax, drenagem')];
  expect(mostra(l, 'torax').map((x) => x.nome)).toEqual(['Tórax, drenagem', 'Tórax, exame', 'Raio X do tórax']);
  expect(mostra(Array.from({ length: 30 }, (_, i) => s(`Exame ${i}`)), 'exame')).toHaveLength(A_MAO);
});
test('pergunta uma coisa por vez, e só o que não dá para saber', () => {
  const servico = s('Exame teste');
  expect(falta(visita, { servico })).toBeNull();
  const conv = { ...visita, convenio: { id: 'c', nome: 'Amil' } };
  expect(falta(conv, { servico })).toBe('convenio');
  expect(falta(conv, { servico, convenio: false })).toBeNull();
  const ficha = { ...conv, quem: [{ id: 'a', nome: 'Marina' }, { id: 'b', nome: 'Davi' }] };
  expect(falta(ficha, { servico })).toBe('quem');
  expect(falta(ficha, { servico, quem: 'b' })).toBe('convenio');
  // Quem trabalha só não escolhe entre uma pessoa.
  expect(falta({ ...visita, quem: [{ id: 'a', nome: 'Marina' }] }, { servico })).toBeNull();
});
test('o pedido leva o serviço da tabela, nunca o preço', () => {
  const servico = s('Exame teste');
  expect(corpo(visita, { servico })).toEqual({ procedimento_id: 'Exame teste' });
  expect(corpo({ ...visita, quem: [{ id: 'a', nome: 'Marina' }] }, { servico, convenio: false })).toEqual({ procedimento_id: 'Exame teste', profissional_id: 'a', convenio: false });
});
