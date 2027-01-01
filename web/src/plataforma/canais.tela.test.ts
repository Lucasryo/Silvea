// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { beforeEach, expect, it, vi } from 'vitest';

const { disse, resposta } = vi.hoisted(() => ({ disse: [] as [string, string][], resposta: { agora: {} as unknown } }));
vi.mock('../nucleo/avisos.svelte', () => ({ avisos: { mostra: (t: string) => disse.push(['bom', t]), ruim: (t: string) => disse.push(['ruim', t]) } }));
vi.mock('../nucleo/api', () => ({
  le: async () => ({ itens: [{ id: 'c1', nome: 'Plantão', tipo: 'slack', dica: 'hooks.slack.com', nivel: 'mal', ativo: true, ultimo_em: null, ultimo_erro: null, versao: 1 }] }),
  pede: async () => resposta.agora,
  recado: String,
}));
import Canais from './Canais.svelte';

const assenta = async (): Promise<void> => {
  for (let n = 0; n < 5; n += 1) await Promise.resolve();
  flushSync();
};
beforeEach(() => {
  disse.length = 0;
});

it.each([
  [{ chegou: false, erro: 'O endereço respondeu 404' }, 'ruim', /404/],
  [{ chegou: true, erro: null }, 'bom', /chegou lá/],
])('o teste do canal diz o que aconteceu de verdade: %o', async (r, tom, frase) => {
  resposta.agora = r;
  const tela = mount(Canais, { target: document.body, props: { manda: true } });
  await assenta();
  [...document.querySelectorAll('button')].find((b) => b.textContent === 'Mandar um teste')!.click();
  await assenta();
  expect(disse).toHaveLength(1);
  expect(disse[0]![0]).toBe(tom);
  expect(disse[0]![1]).toMatch(frase);
  await unmount(tela);
});
