// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Contas } from '../areas/calculos/estado.svelte';
import { SISTEMAS } from '../areas/sistemas';
import type { Fio } from '../nucleo/aovivo';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Atendimento, Eu } from '../nucleo/tipos';

/** Abrir a consulta pergunta cada coisa uma vez, e a resposta que ficou velha no caminho não aparece. */
const a = (quem: string, texto = ''): Atendimento => ({
  id: `a-${quem}`, versao: 1, compromisso_id: null, situacao: 'aberto', paciente: { id: quem, nome: quem, nascimento: '1980-01-01' }, profissional: { id: 'marina', nome: 'Marina' },
  comecou_em: new Date(sessao.agora).toISOString(), encerrou_em: null, evolucao: '', texto, queixa: '', exame: '', conduta: '', alergias: [], alergias_contadas: [], receitas: [], ajuda_ia: [], adendos: [], marcas: [],
}) as unknown as Atendimento;
let pediu: { u: string; valores: unknown }[];
/** O peso de cada pessoa na ficha: é o que as contas e os sinais respondem. */
let peso: Record<string, number>;
/** Segura as respostas até o teste soltar. Cada uma leva o que o servidor tinha quando o pedido chegou. */
let segura: Promise<void> | null;
let avisa: Fio['addEventListener'] extends (t: string, f: infer F) => void ? Map<string, F> : never;
let tela: Record<string, unknown> | undefined;
let Folha: typeof import('./Folha.svelte').default;
let passos: typeof import('../desfazer/passos.svelte').passos;
let Classe: typeof Contas;

const assenta = async (ms = 60): Promise<void> => {
  for (let i = 0; i < ms / 5; i++) {
    flushSync();
    await new Promise((ok) => setTimeout(ok, 5));
  }
};
const vezes = (parte: string): number => pediu.filter((x) => x.u.includes(parte)).length;
const CONTAS = '/calculos';
const SINAIS = 'avaliacoes?ficha=sinais';
const abre = (x: Atendimento): void => void (tela = mount(Folha, { target: document.body, props: { a: x, onoutra: async () => {} } }));
const fecha = async (): Promise<void> => {
  if (tela) await unmount(tela);
  tela = undefined;
};
const sinais = (): string => document.querySelector('.agora')?.textContent ?? '';

beforeEach(async () => {
  [pediu, peso, segura, avisa] = [[], { teresa: 60, caio: 90 }, null, new Map()];
  vi.stubGlobal('scrollTo', () => {});
  vi.stubGlobal('EventSource', class {
    onopen = null;
    addEventListener(t: string, f: (e: MessageEvent<string>) => void): void { avisa.set(t, f); }
    close(): void { /* nada */ }
  });
  vi.stubGlobal('fetch', async (u: string, i: RequestInit = {}) => {
    const c = String(u), quem = /pacientes\/(\w+)/.exec(c)?.[1] ?? '';
    pediu.push({ u: c, valores: i.body ? (JSON.parse(String(i.body)) as { valores?: unknown }).valores : null });
    const kg = peso[quem];
    const r = c.includes(CONTAS) ? { contas: [{ id: 'imc', nome: 'IMC', resultado: { valor: kg, texto: String(kg), unidade: 'kg/m²' }, usou: [], falta: [], avisos: [], mais: [], no_tempo: [] }], fora: {} }
      : c.includes(SINAIS) ? { itens: [{ id: 's', ficha: 'sinais', quando: new Date(sessao.agora).toISOString(), por: 'Paula', valores: { peso: kg }, contas: {}, faltou: {}, nota: null, atendimento_id: null, versao: 1 }] }
      : c.endsWith('/fichas') ? { itens: [{ id: 'sinais', area: 'medica', nome: 'Sinais', texto: '', partes: [{ nome: '', campos: [{ id: 'peso', nome: 'Peso', tipo: 'numero', unidade: 'kg', casas: 0 }] }], contas: [], linhas: ['peso'] }] }
      : c.endsWith('/areas') ? { itens: [{ id: 'medica', nome: 'Médica', escolhida: true, modulos: [] }], minha: 'medica' }
      : { itens: [] };
    await segura;
    return new Response(JSON.stringify(r), { status: 200 });
  });
  sessao.sistemas = { SISTEMAS } as unknown as typeof sessao.sistemas;
  sessao.eu = { usuario: { id: 'u', nome: 'Marina', profissional_id: 'marina' }, clinica: { id: 'c', fuso: 'America/Sao_Paulo' }, modulos: ['calculos', 'modelos_especialidade'], permissoes: ['Prescrever', 'EditarProntuario', 'LerProntuario', 'VerProntuario'], areas: ['medica'], area: 'medica' } as unknown as Eu;
  aoVivo.liga();
  Folha = (await import('./Folha.svelte')).default;
  ({ passos } = await import('../desfazer/passos.svelte'));
  ({ Contas: Classe } = await import('../areas/calculos/estado.svelte'));
});
afterEach(async () => {
  await fecha();
  aoVivo.desliga();
  sessao.eu = null;
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

// O primeiro teste do arquivo é a primeira consulta depois de abrir o sistema: as fichas da clínica ainda não vieram.
it('abrir a consulta pergunta as contas e os sinais uma vez só', async () => {
  abre(a('teresa'));
  await vi.waitFor(() => expect(sinais()).toContain('60'), 5_000);
  await assenta(200);
  expect([vezes(CONTAS), vezes(SINAIS)]).toEqual([1, 1]);
});
it('com número já escrito no texto, o primeiro pedido já leva o número', async () => {
  abre(a('teresa', 'Peso 72 kg.'));
  await assenta(200);
  expect(pediu.filter((x) => x.u.includes(CONTAS)).map((x) => x.valores)).toEqual([{ peso: 72 }]);
});
it('mediram enquanto os sinais ainda vinham: fica o número novo', async () => {
  let solta = (): void => {};
  segura = new Promise((ok) => (solta = ok));
  abre(a('teresa'));
  await assenta();
  segura = null;
  peso.teresa = 61;
  avisa.get('mudou')!(new MessageEvent('mudou', { data: JSON.stringify({ tipo: 'avaliacao', id: 'teresa', versao: 1 }) }));
  await assenta();
  expect(sinais()).toContain('61');
  solta();
  await assenta();
  expect(sinais()).toContain('61');
});
it('trocou de pessoa com os pedidos no caminho: o que é da outra não aparece', async () => {
  let solta = (): void => {};
  segura = new Promise((ok) => (solta = ok));
  abre(a('teresa'));
  await assenta();
  await fecha();
  segura = null;
  abre(a('caio'));
  await assenta();
  solta();
  await assenta();
  expect(sinais()).toContain('90');
  expect(sinais()).not.toContain('60');
});
it('guardou uma medida enquanto as contas ainda vinham: a resposta de antes não aparece, e a nova chega', async () => {
  let solta = (): void => {};
  segura = new Promise((ok) => (solta = ok));
  const c = new Classe('teresa');
  void c.le();
  await assenta(20);
  peso.teresa = 61;
  passos.vez++;
  flushSync();
  segura = null;
  solta();
  await assenta(20);
  expect(c.lista).toBeNull();
  await assenta(300);
  expect(c.lista?.[0]?.resultado?.valor).toBe(61);
  expect(vezes(CONTAS)).toBe(2);
  c.larga();
});
it('escrever enquanto as contas vêm não pede de novo, e um número novo pede', async () => {
  let solta = (): void => {};
  segura = new Promise((ok) => (solta = ok));
  const c = new Classe('teresa');
  void c.le();
  for (let i = 0; i < 5; i++) {
    c.doTexto([]);
    await assenta(10);
  }
  expect(vezes(CONTAS)).toBe(1);
  c.doTexto([{ campo: 'peso', valor: 72, de: 0, ate: 7, chama: ['imc'] }]);
  await assenta(20);
  solta();
  await assenta(20);
  expect(pediu.filter((x) => x.u.includes(CONTAS)).map((x) => x.valores)).toEqual([null, { peso: 72 }]);
  c.larga();
});
it('o pedido que falhou não tranca: o texto seguinte pede de novo', async () => {
  const c = new Classe('teresa');
  const certo = globalThis.fetch;
  vi.stubGlobal('fetch', async () => new Response('{"erro":{"codigo":"interno"}}', { status: 400 }));
  await c.le().catch(() => {});
  vi.stubGlobal('fetch', certo);
  c.doTexto([]);
  await assenta(40);
  expect(c.lista).toHaveLength(1);
  c.larga();
});
