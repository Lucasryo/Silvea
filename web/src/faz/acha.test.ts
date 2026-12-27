import { beforeEach, describe, expect, it, vi } from 'vitest';

const p = (id: string, nome: string, nome_social: string | null = null) => ({ id, nome, nome_social, nascimento: null });
const CASA = [p('n', 'Nair Coelho'), p('c', 'Carla Menezes'), p('a', 'Anabela Prado'), p('m', 'Maria Eduarda Lopes', 'Duda Lopes'), p('j1', 'João Pires'), p('j2', 'João Vidal'), p('t', 'Thor')];
const liso = (t: string): string => t.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
/** Como o servidor: cada palavra é o começo de uma palavra do nome. No animal, o nome do tutor conta. */
const le = vi.fn(async (u: string) => {
  const w = liso(decodeURIComponent(u.split('=')[1]!)).split(/[^a-z0-9]+/).filter((x) => x.length > 1);
  return { itens: CASA.filter((x) => { const n = liso(`${x.nome} ${x.nome_social ?? ''} ${x.id === 't' ? 'Renata Lima' : ''}`).split(' '); return w.every((y) => n.some((z) => z.startsWith(y))); }) };
});
vi.mock('../nucleo/api', () => ({ le }));
const { acha } = await import('./acha');
const { ehDoPedido } = await import('./entende');
const { recepcao } = await import('./contextos');
const doPedido = (w: string): boolean => ehDoPedido(w, recepcao);
const v = async (t: string, tutor = false) => { const r = await acha(t, { doPedido, tutor }); return [r.por, r.certos.map((x) => x.id), r.quase.map((x) => x.id)]; };

describe('de quem é o nome dito', () => {
  beforeEach(() => void le.mockClear());
  it('todas as palavras do nome batem: é a pessoa', async () => {
    expect(await v('Nair')).toEqual(['Nair', ['n'], []]);
    expect(await v('nair coelho')).toEqual(['nair coelho', ['n'], []]);
    expect(await v('Duda Lopes')).toEqual(['Duda Lopes', ['m'], []]);
    expect(await v('João')).toEqual(['João', ['j1', 'j2'], []]);
  });
  it('palavra do pedido sobra, e a pessoa continua a mesma', async () => {
    expect(await v('Nair Coelho retorno')).toEqual(['Nair Coelho', ['n'], []]);
    expect(await v('Nair amanhã')).toEqual(['Nair', ['n'], []]);
    expect(await v('Nair consulta')).toEqual(['Nair', ['n'], []]);
  });
  it('sobrenome que não bate nunca vira a única com aquele primeiro nome', async () => {
    expect(await v('Carla Souza')).toEqual(['Carla Souza', [], ['c']]);
    expect(await v('Nair Coelho Batista')).toEqual(['Nair Coelho Batista', [], ['n']]);
    expect(await v('João Batista')).toEqual(['João Batista', [], ['j1', 'j2']]);
  });
  it('só o começo do nome não basta: Ana não é Anabela', async () => {
    expect(await v('Ana')).toEqual(['Ana', [], ['a']]);
  });
  it('dedo trocado e nome que não existe', async () => {
    expect(await v('Nayr Coelho')).toEqual(['Nayr Coelho', [], ['n']]);
    expect(await v('Zeferino Quadros')).toEqual(['Zeferino Quadros', [], []]);
  });
  it('no animal, o nome do tutor confirma, e só o do tutor pergunta qual animal', async () => {
    expect(await v('Thor da Renata', true)).toEqual(['Thor da Renata', ['t'], []]);
    expect(await v('Renata', true)).toEqual(['Renata', [], ['t']]);
    expect(await v('Thor da Paula', true)).toEqual(['Thor da Paula', [], ['t']]);
  });
});
