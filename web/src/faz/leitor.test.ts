import { afterEach, expect, it } from 'vitest';
import { dona, psicologa } from './contextos';
import { entende } from './entende';
import { lePedido, troca } from './leitor';

afterEach(() => troca(entende));
it('sem outro leitor, valem as regras', async () => expect(await lePedido('atestado de 2 dias pra Nair', dona)).toEqual(entende('atestado de 2 dias pra Nair', dona)));
it('outro leitor passa pela mesma peneira: a psicóloga não ganha receita por ele', async () => {
  troca((frase) => ({ lida: frase, passos: [{ faz: 'receita', frase }, { faz: 'atestado', frase }] }));
  expect((await lePedido('qualquer coisa', psicologa)).passos.map((p) => p.faz)).toEqual(['atestado']);
});
it('se o outro falha, as regras respondem', async () => {
  troca(() => Promise.reject(new Error('sem rede')));
  expect((await lePedido('atestado de 2 dias pra Nair', dona)).passos[0]?.faz).toBe('atestado');
});
