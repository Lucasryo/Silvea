// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { ItemReceita } from '../nucleo/tipos';
import type { Campos } from './estado.svelte';
import { itemDe } from './frase';

/** Num item, a frase do papel é uma só: a escrita ou a tocada. */
const nada = (): void => {};
let peca: Record<string, unknown> | undefined;
const pede = vi.fn(async (_m: string, _u: string, c: { itens: ItemReceita[] }) => ({ itens: [{ ...c.itens[0]!, no_papel: 'Tomar 2 comprimidos de 12 em 12 horas.' }] }));
vi.mock('../nucleo/api', async (de) => ({ ...(await de<object>()), pede }));
const { default: Remedio } = await import('./Remedio.svelte');
const { default: Solto } = await import('./Solto.svelte');
const botao = (t: string): HTMLButtonElement | undefined => [...document.querySelectorAll('button')].find((b) => b.textContent.trim().startsWith(t));
const texto = (): string => document.body.textContent.replace(/\s+/g, ' ');
const abre = (x: Partial<ItemReceita>, mais: object = {}): { tocou: Campos[]; escreveu: string[] } => {
  const foi = { tocou: [] as Campos[], escreveu: [] as string[] };
  const props = { x: { ...itemDe({ id: 'm1', nome: 'Losartana 50 mg', unidade: 'comprimido' }), chave: 'l1', total: 0, ...x }, n: 0, aberto: true, leitura: false, avisos: [], falta: undefined, desconhecido: false, onabre: nada, onescreve: (t: string) => foi.escreveu.push(t), ontoca: (c: Campos) => foi.tocou.push(c), onobserva: nada, onconta: nada, onajusta: nada, ontipo: nada, onsepara: nada, misturado: undefined, ontroca: nada, ontira: nada, ...mais };
  peca = mount(Remedio, { target: document.body, props: props as never });
  flushSync();
  return foi;
};
beforeEach(() => void (Element.prototype.animate ??= (() => ({ cancel: nada, finished: Promise.resolve(), onfinish: null })) as unknown as Element['animate']));
afterEach(() => {
  if (peca) void unmount(peca);
  peca = undefined;
  document.body.innerHTML = '';
  pede.mockClear();
});

it('tocar num item escrito mostra as duas frases, e só a escolhida fica', async () => {
  const foi = abre({ jeito: 'texto', instrucao: '1 comprimido de 8/8h se a dor voltar' });
  botao('Trocar por toques')!.click();
  flushSync();
  botao('2 comprimidos')!.click();
  await vi.waitFor(() => expect(texto()).toContain('Qual das duas vai no papel?'));
  expect(texto()).toMatch(/O que está escrito ?1 comprimido de 8\/8h se a dor voltar.*O que você tocou ?Tomar 2 comprimidos/);
  // A frase tocada se monta sem a escrita: uma nunca entra na outra.
  expect(pede.mock.calls.at(-1)![2].itens[0]).toMatchObject({ jeito: 'campos', instrucao: '', dose: 2 });
  expect([foi.tocou, foi.escreveu]).toEqual([[], []]);
  botao('O que você tocou')!.click();
  expect(foi.tocou).toMatchObject([{ dose: 2 }]);
});
it('creme não pede quanto, e nada do que se engole é oferecido para ele', () => {
  abre({ unidade: 'aplicação', vezes: 2, no_papel: 'Aplicar 2 vezes por dia.' });
  expect(document.querySelector('[aria-label="Quanto"]')).toBeNull();
  expect(texto()).not.toMatch(/copo de água|depois de comer|em jejum/);
  expect(texto()).toContain('Aplicar 2 vezes por dia.');
});
it('a sugestão não repete nem contradiz a observação', () => {
  abre({ vezes: 1, dose: 1, instrucao: 'de manhã, em jejum', no_papel: 'Tomar 1 comprimido uma vez por dia.' });
  expect(botao('à noite')).toBeUndefined();
  expect(botao('depois de comer')).toBeUndefined();
  expect(botao('com um copo de água')).toBeDefined();
});
it('nome da lista de marcas não pede conferência; o que ninguém conhece pede', () => {
  abre({ medicamento_id: null, nome: 'Lacrifilm', unidade: 'gota', jeito: 'texto', instrucao: '1 gota 4x ao dia' });
  expect(texto()).not.toMatch(/Não conheço/);
  void unmount(peca!);
  document.body.innerHTML = '';
  abre({ medicamento_id: null, nome: 'Xilaroba', jeito: 'texto', instrucao: '1 por dia' }, { desconhecido: true });
  expect(texto()).toContain('Não conheço este nome');
});
it('o texto mudou: as duas frases lado a lado, e cada botão diz o que faz', () => {
  const foi: string[] = [];
  const props = $state({ nome: 'Losartana 50 mg', era: '1 comprimido por dia', agora: { nome: 'losartana 100 mg', como: '2 por dia' } as { nome: string; como: string } | null, onagora: () => foi.push('texto'), onfica: () => foi.push('receita') });
  peca = mount(Solto, { target: document.body, props: props as never });
  flushSync();
  expect(texto()).toMatch(/Na receita.*1 comprimido por dia.*No texto, agora.*losartana 100 mg.*2 por dia/);
  botao('Na receita')!.click();
  botao('No texto, agora')!.click();
  expect(foi).toEqual(['receita', 'texto']);
  props.agora = null;
  flushSync();
  expect(texto()).toMatch(/Não manda mais tomar.*Tirar da receita/);
});
