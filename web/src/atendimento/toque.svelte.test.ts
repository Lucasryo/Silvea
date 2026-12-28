// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { ErroApi } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Encerra from './Encerra.svelte';
import type { Ficha, Servicos } from './ficha.svelte';

/** A janela de encerrar com toque de verdade: vai para o servidor o serviço que quem atendeu está vendo na hora do PIN. */
const servico = (id: string, nome: string): Servicos['itens'][number] => ({ id, nome, duracao_min: 45, especialidade: null });
const consulta = servico('consulta', 'Consulta');
const retorno = servico('retorno', 'Retorno');
const exame = servico('exame', 'Exame');
const marcou = (s: typeof consulta, fechado = false): Servicos['marcado'] => ({ ...s, tipo_id: s.id, fechado });

let foram: string[];
let janela: Record<string, unknown> | undefined;
/** `marcados` é o que a recepção tinha marcado a cada vez que a tela perguntou. `recusa` é a primeira resposta do servidor. */
async function abre(marcados: Servicos['marcado'][], recusa?: ErroApi): Promise<void> {
  const dados = { id: 'a1', compromisso_id: null, paciente: { id: 'teresa', nome: 'Teresa Prado' }, profissional: { id: 'marina' }, ajuda_ia: [], ajuda_ia_contada_em: null };
  let servicos = $state.raw<Servicos | null>(null);
  const f = {
    dados,
    texto: 'Dor de garganta.',
    estado: 'salvo',
    get servicos() {
      return servicos;
    },
    buscaServicos: async () => void (servicos = { itens: [consulta, retorno], marcado: marcados.shift() ?? null }),
    encerra: async (_pin: string, s = '') => {
      foram.push(s);
      const e = recusa;
      recusa = undefined;
      if (e) throw e;
      return null;
    },
  };
  const nada = (): void => {};
  janela = mount(Encerra, { target: document.body, props: { f: f as unknown as Ficha, nome: 'Teresa Prado', falta: [], nLacunas: 0, tratamentos: [], fecha: nada, onresolve: nada, onparte: nada, onguardou: nada } });
  await vi.waitUntil(() => servicos);
  flushSync();
}
const espera = <T>(acha: () => T): Promise<NonNullable<T>> => vi.waitUntil(acha, { timeout: 10_000 }) as Promise<NonNullable<T>>;
const escolhido = (): string | undefined => document.querySelector('[aria-pressed="true"]')?.textContent.trim();
async function assina(): Promise<void> {
  const n = foram.length;
  const pin = await espera(() => document.querySelector<HTMLInputElement>('input[type="password"]:not([disabled])'));
  pin.value = '1234';
  pin.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
  document.querySelector<HTMLButtonElement>('form button.tinta')!.click();
  await espera(() => foram.length > n);
}

// A lista desce só na hora: com a máquina cheia, isso passa dos cinco segundos de sempre.
vi.setConfig({ testTimeout: 30_000 });
beforeEach(() => {
  foram = [];
  sessao.eu = { permissoes: [], modulos: [], usuario: { id: 'u', tem_pin: true } } as unknown as Eu;
  vi.stubGlobal('scrollTo', () => {});
  vi.stubGlobal('fetch', async () => new Response('{"itens":[]}', { headers: { 'content-type': 'application/json' } }));
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('o serviço da recepção já aparece escolhido: sem ninguém tocar nele, é ele que vai', async () => {
  await abre([marcou(consulta)]);
  await espera(() => escolhido()?.startsWith('Consulta'));
  await assina();
  expect(foram).toEqual(['consulta']);
});
it('quem atendeu trocou: vai o que ela tocou', async () => {
  await abre([marcou(consulta)]);
  (await espera(() => [...document.querySelectorAll('button')].find((b) => b.textContent.trim().startsWith('Retorno')))).click();
  flushSync();
  await assina();
  expect(foram).toEqual(['retorno']);
});
it('a recepção trocou na hora do PIN e o servidor recusou: a tela mostra o novo antes de assinar de novo', async () => {
  await abre([marcou(exame), marcou(retorno)], new ErroApi(422, 'servico_de_outro', 'Escolha um serviço que você faz.'));
  await espera(() => escolhido()?.startsWith('Exame'));
  await assina();
  await espera(() => escolhido()?.startsWith('Retorno'));
  await assina();
  expect(foram).toEqual(['exame', 'retorno']);
});
it('o que a recepção já fechou não se escolhe, e nada vai', async () => {
  await abre([marcou(consulta, true)]);
  await assina();
  expect(foram).toEqual(['']);
});
