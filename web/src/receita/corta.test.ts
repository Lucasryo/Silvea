import { readFileSync, writeFileSync } from 'node:fs';
import { beforeAll, describe, expect, it } from 'vitest';
import exemplos from './cobre.exemplos.json';
import { sobrou } from './cobre';
import { corta } from './corta';
import { listas, prontos } from './separa';

/** Textos inventados e o que se tira de cada um. O servidor lê o mesmo arquivo, em `cobre.rs`: as duas contas têm de dar igual. */
export interface Exemplo { t: string; itens: [string, string][]; fora: [string, string][]; perguntas: [string, string][]; sobrou: string[] }
export const exemplo = (t: string): Exemplo => {
  const c = corta(t, listas());
  return {
    t, itens: c.itens.map((x) => [x.nome, x.como]), fora: c.fora.map((x) => [x.classe, x.trecho]), perguntas: c.perguntas.map((x) => [x.porque, x.trecho]),
    sobrou: sobrou(t, { itens: c.itens, vistos: [...c.fora, ...c.perguntas].map((x) => x.trecho) }).map((x) => x.trecho),
  };
};
describe('a tela e o servidor cortam igual', () => {
  beforeAll(() => prontos());
  it('os exemplos dizem o que a leitura faz hoje: mudou a regra, rode com ESCREVE=1 e leia a diferença', () => {
    if (process.env.ESCREVE) writeFileSync(new URL('./cobre.exemplos.json', import.meta.url), `[\n${exemplos.map((x) => JSON.stringify(exemplo(x.t))).join(',\n')}\n]\n`);
    else if (process.env.COBRE_TEXTOS) writeFileSync(`${process.env.COBRE_TEXTOS}.certos.json`, JSON.stringify((JSON.parse(readFileSync(process.env.COBRE_TEXTOS, 'utf8')) as string[]).map(exemplo)));
    else for (const x of exemplos) expect(exemplo(x.t)).toEqual(x);
  });
});
