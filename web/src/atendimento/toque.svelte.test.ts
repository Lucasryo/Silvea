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
/** O que já foi escrito na consulta. */
let perguntada: string | null = '2026-12-01T12:00:00Z';
let receitas: { id: string; situacao: string; itens: unknown[] }[] = [];
let texto = 'Dor de garganta.';
let janela: Record<string, unknown> | undefined;
/** `marcados` é o que a recepção tinha marcado a cada vez que a tela perguntou. `recusa` é a primeira resposta do servidor. */
async function abre(marcados: Servicos['marcado'][], recusa?: ErroApi): Promise<void> {
  const dados = { id: 'a1', compromisso_id: null, paciente: { id: 'teresa', nome: 'Teresa Prado' }, profissional: { id: 'marina' }, ajuda_ia: [], ajuda_ia_contada_em: null, receitas, alergias: [], alergia_perguntada: perguntada };
  let servicos = $state.raw<Servicos | null>(null);
  const f = {
    dados,
    texto,
    estado: 'salvo',
    get servicos() {
      return servicos;
    },
    recarrega: async () => {},
    guardaTudo: async () => true,
    escreve: (t: string) => escrito.push(t),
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
  janela = mount(Encerra, { target: document.body, props: { f: f as unknown as Ficha, nome: 'Teresa Prado', falta: [], nLacunas: 0, tratamentos: [], fecha: nada, onresolve: nada, onparte: nada, onguardou: nada, onpapel: nada, onassinou: () => foram.push('abre os papéis') } });
  await vi.waitUntil(() => servicos);
  flushSync();
}
/** O que a janela acrescentou ao texto da consulta. */
const escrito: string[] = [];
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
  receitas = [];
  texto = 'Dor de garganta.';
  perguntada = '2026-12-01T12:00:00Z';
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

/** A consulta tem uma receita pronta: o mesmo PIN assina as duas, a receita antes. */
const item = { medicamento_id: 'm', nome: 'Losartana 50 mg', unidade: 'comprimido', tipo: 'simples', dose: 1, vezes: 1, se_precisar: false, dias: 30, continuo: false, instrucao: '', quantidade: 30 };
function comReceita(assinar: () => Response): string[] {
  const pediu: string[] = [];
  receitas = [{ id: 'r1', situacao: 'rascunho', itens: ['Losartana'] }];
  sessao.eu = { permissoes: ['Prescrever', 'EditarProntuario'], modulos: [], usuario: { id: 'u', tem_pin: true, profissional_id: 'marina' } } as unknown as Eu;
  const j = (o: unknown, status = 200): Response => new Response(JSON.stringify(o), { status, headers: { 'content-type': 'application/json' } });
  vi.stubGlobal('fetch', async (u: RequestInfo | URL, o?: RequestInit) => {
    const r = String(u instanceof Request ? u.url : u).replace(/^.*\/api/, '');
    if (o?.method === 'POST') pediu.push(r);
    if (r.endsWith('/receitas/r1/assinar')) return assinar();
    if (r.endsWith('/receitas/r1')) return j({ id: 'r1', versao: 4, situacao: 'rascunho', avisos: [], itens: [item] });
    return j({ itens: [] });
  });
  return pediu;
}
const assinarCom = (t: string): Promise<HTMLButtonElement> => espera(() => [...document.querySelectorAll<HTMLButtonElement>('form button.tinta')].find((b) => b.textContent.includes(t)));
it('a receita pronta aparece marcada, sai no mesmo PIN e vem para imprimir', async () => {
  const pediu = comReceita(() => new Response('{}', { headers: { 'content-type': 'application/json' } }));
  await abre([marcou(consulta, true)]);
  await assinarCom('e 1 papel');
  expect(document.body.textContent).toContain('Losartana 50 mg');
  await assina();
  await espera(() => foram.includes('abre os papéis'));
  expect(pediu.filter((r) => r.includes('assinar'))).toHaveLength(1);
  expect(foram).toEqual(['', 'abre os papéis']);
});
it('receita a sair sem ninguém ter perguntado de alergia: a pergunta está na própria janela', async () => {
  comReceita(() => new Response('{}'));
  perguntada = null;
  await abre([marcou(consulta, true)]);
  await espera(() => document.body.textContent.includes('Ninguém perguntou de alergia a Teresa'));
});
it('desmarcada, ela fica como rascunho e só a consulta encerra', async () => {
  const pediu = comReceita(() => new Response('{}'));
  await abre([marcou(consulta, true)]);
  await assinarCom('e 1 papel');
  document.querySelector<HTMLElement>('[aria-label="Assinar Receita"], input[name="Assinar Receita"]')!.click();
  flushSync();
  await assinarCom('Assinar e encerrar');
  await assina();
  expect(pediu.filter((r) => r.includes('assinar'))).toEqual([]);
  expect(foram).toEqual(['']);
});
it('papel que não sai segura a consulta aberta, e a linha dele diz por quê', async () => {
  comReceita(() => new Response(JSON.stringify({ erro: { codigo: 'versao_antiga', mensagem: 'A receita mudou em outra tela.' } }), { status: 409, headers: { 'content-type': 'application/json' } }));
  await abre([marcou(consulta, true)]);
  await assinarCom('e 1 papel');
  const pin = await espera(() => document.querySelector<HTMLInputElement>('input[type="password"]:not([disabled])'));
  pin.value = '1234';
  pin.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
  (await assinarCom('e 1 papel')).click();
  await espera(() => document.body.textContent.includes('A consulta continua aberta'));
  expect(foram).toEqual([]);
});
it('alergia escrita nesta consulta e fora da ficha segura o PIN, e um toque registra', async () => {
  const pediu = comReceita(() => new Response('{}', { headers: { 'content-type': 'application/json' } }));
  sessao.eu = { ...sessao.eu!, permissoes: ['Prescrever', 'EditarProntuario', 'RegistrarAlergia'] } as unknown as Eu;
  receitas = [{ id: 'r1', situacao: 'rascunho', itens: [item] }];
  texto = 'Alérgica a penicilina. Losartana 50 mg 1 comprimido por dia, uso contínuo.';
  perguntada = null;
  await abre([marcou(consulta)]);
  const b = await espera(() => [...document.querySelectorAll('button')].find((x) => x.textContent.trim() === 'Registrar penicilina na ficha'));
  expect(document.querySelector<HTMLInputElement>('input[type="password"]')!.disabled).toBe(true);
  expect(document.body.textContent).not.toContain('Ninguém perguntou de alergia');
  b.click();
  await espera(() => pediu.some((u) => u.endsWith('/pacientes/teresa/alergias')));
  expect(foram).toEqual([]);
});
it('o remédio do texto que não está na receita aparece na tela de encerrar', async () => {
  comReceita(() => new Response('{}'));
  receitas = [{ id: 'r1', situacao: 'rascunho', itens: [item] }];
  texto = 'Losartana 50 mg 1 comprimido por dia. Passar Nebacetin no local 2x/dia.';
  await abre([marcou(consulta)]);
  await espera(() => document.body.textContent.includes('Nebacetin'));
});

/** O que o servidor relê na consulta, com a lista inteira de marcas. */
function relendo(relido: Record<string, unknown>, avisos: unknown[] = []): { foi: string[]; assinou: string[] } {
  const antes = comReceita(() => new Response('{}')), base = fetch, assinou: string[] = [];
  const j = (o: unknown): Response => new Response(JSON.stringify(o), { headers: { 'content-type': 'application/json' } });
  receitas = [{ id: 'r1', situacao: 'rascunho', itens: [item] }];
  vi.stubGlobal('fetch', async (u: string, o?: RequestInit) => {
    if (/\/(?:relido|trechos)$/.test(String(u)) && o?.method !== 'POST') return j({ alergias: [], respondidas: [], faltam: [], ...relido });
    if (String(u).endsWith('/trechos')) {
      antes.push(String(o?.body));
      relido.faltam = [];
      return new Response(null, { status: 204 });
    }
    if (String(u).endsWith('/receitas/r1')) return j({ id: 'r1', versao: 4, situacao: 'rascunho', avisos, itens: [item] });
    if (String(u).endsWith('/assinar')) assinou.push(String(o?.body));
    return base(u, o);
  });
  return { foi: antes, assinou };
}
const botao = (t: string): Promise<HTMLButtonElement> => espera(() => [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === t));
it('o pedaço que só o servidor conhece segura o PIN, e a resposta fica na consulta', async () => {
  const sei = (nome: string, trecho: string): object => ({ trecho, porque: 'nao_sei', itens: [{ nome, como: '', trecho }] });
  const { foi, assinou } = relendo({ faltam: [sei('Lacrifilm', 'vou passar lacrifilm'), sei('Lacrilube', 'lacrilube à noite')] });
  texto = 'Olho seco, vou passar lacrifilm. lacrilube à noite.';
  await abre([marcou(consulta)]);
  const todos = await botao('Nenhum dos 2 é para a receita');
  expect(document.body.textContent).toContain('Antes, diga embaixo');
  expect(document.querySelector<HTMLInputElement>('input[type="password"]')!.disabled).toBe(true);
  todos.click();
  await espera(() => !document.body.textContent.includes('Nenhum dos 2'));
  await assinarCom('e 1 papel');
  await assina();
  await espera(() => foram.includes('abre os papéis'));
  expect(foi).toContain('{"trechos":["vou passar lacrifilm","lacrilube à noite"]}');
  expect(assinou).toHaveLength(1);
});
it('o remédio que saiu da receita por causa da alergia não é perguntado: a linha se acrescenta num toque', async () => {
  const linha = 'Amoxicilina não foi prescrito por causa da alergia.';
  relendo({ trocados: [{ nome: 'Amoxicilina', trecho: 'ia dar amoxicilina', linha }] });
  texto = 'Infecção de garganta. Ia dar amoxicilina, troquei por azitromicina.';
  await abre([marcou(consulta)]);
  const b = await botao('Acrescentar ao texto');
  expect(document.body.textContent).toContain('Amoxicilina está no texto e não na receita');
  expect(document.body.textContent).not.toContain('diga embaixo se o que está no texto entra na receita');
  b.click();
  flushSync();
  expect(escrito.at(-1)).toContain(linha);
  await espera(() => !document.body.textContent.includes('Acrescentar ao texto'));
});
it('a alergia que só o servidor leu segura o PIN, e "Não é alergia" fica guardada na consulta', async () => {
  const relido = { alergias: ['Novalgina'] };
  const { foi } = relendo(relido);
  texto = 'NOVALGINA: teve placas, alergia.';
  await abre([marcou(consulta)]);
  const b = await botao('Não é alergia de Teresa');
  expect(document.querySelector<HTMLInputElement>('input[type="password"]')!.disabled).toBe(true);
  relido.alergias = [];
  relendo({ respondidas: ['novalgina'] });
  b.click();
  await espera(() => !document.body.textContent.includes('Você escreveu alergia'));
  await assinarCom('e 1 papel');
  expect(foi).toEqual([]);
});
