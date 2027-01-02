import { beforeEach, expect, it, vi } from 'vitest';

const pede = vi.fn();
vi.mock('../nucleo/api', async (de) => ({ ...(await de<object>()), pede }));
const { assinaLote } = await import('./lote');

const l = ['a', 'b', 'c'].map((id) => ({ tipo: 'receita' as const, id, versao: 1 }));
const sim = (id: string) => ({ id, assinado: true });
const nao = (id: string, codigo: string, mensagem = 'Motivo.') => ({ id, assinado: false, erro: { codigo, mensagem } });
const vem = (...itens: unknown[]) => pede.mockResolvedValueOnce({ aviso_certificado: null, itens });
const foram = () => pede.mock.calls.map((c) => (c[2] as { itens: { id: string }[] }).itens.map((i) => i.id).join(''));
beforeEach(() => void pede.mockReset());

it('pede o resto até acabar, e conta a cada volta', async () => {
  vem(sim('a'), nao('b', 'falta'), nao('c', 'falta'));
  vem(nao('b', 'versao_antiga'), nao('c', 'falta'));
  vem(sim('c'));
  const contas: number[] = [];
  const r = await assinaLote('1234', l, (f) => contas.push(f.length));
  expect([foram(), contas, r.itens.map((i) => i.assinado)]).toEqual([['abc', 'bc', 'c'], [1, 2, 3], [true, false, true]]);
});
it('resposta que se perdeu não assina de novo: o que já saiu conta como assinado', async () => {
  vem(nao('a', 'assinada'), nao('b', 'emitido'), sim('c'));
  expect((await assinaLote('1234', l)).itens.every((i) => i.assinado)).toBe(true);
});
it('servidor que não tira nenhum da fila não vira um pedido sem fim', async () => {
  vem(nao('a', 'falta'), nao('b', 'falta'), nao('c', 'falta'));
  const r = await assinaLote('1234', l);
  expect([pede.mock.calls.length, r.itens.map((i) => i.erro?.codigo)]).toEqual([1, ['falta', 'falta', 'falta']]);
});
const FORA = 'O VIDaaS não respondeu agora. Nada foi assinado, e o que você escreveu continua aqui. Tente de novo.';
it('certificado em nuvem que parou vira um recado só, depois de contar os que saíram', async () => {
  vem(sim('a'), nao('b', 'nuvem_fora', FORA), nao('c', 'nuvem_fora', FORA));
  let contou: unknown[] = [];
  await expect(assinaLote('1234', l, (f) => (contou = [...f]))).rejects.toMatchObject({ codigo: 'nuvem_fora', message: 'O VIDaaS não respondeu agora. 1 papel já saiu assinado, e o resto continua esperando. Tente de novo.' });
  expect([contou, pede.mock.calls.length]).toEqual([[sim('a')], 1]);
});
it('sem nenhum assinado, o recado do servidor fica como veio', async () => {
  vem(nao('a', 'nuvem_fora', FORA), nao('b', 'nuvem_fora', FORA), nao('c', 'nuvem_fora', FORA));
  await expect(assinaLote('1234', l)).rejects.toMatchObject({ message: FORA });
});
