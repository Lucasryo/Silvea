// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import { somaDias } from '../nucleo/tempo';
import type { Eu } from '../nucleo/tipos';
import type { Recibo } from '../recibos/tipos';
import type { Balcao } from './chave';
import PopReceber from './PopReceber.svelte';

/**
 * A janela Receber inteira, com toque de verdade. Do dinheiro que já entrou só se vê ou se dá o recibo: nenhum toque
 * ali pode receber o que ainda falta pagar.
 */
const pago = { id: 'pago', descricao: 'Limpeza', valor: 10_000, forma: 'dinheiro' as const, quando: '2026-12-27T13:00:00Z', devolvido: 0, daqui: true };
const falta = { id: 'falta', descricao: 'Limpeza', valor: 12_000, vence_em: '2026-12-27', atrasado: false, parcela: null, parcelas: null, versao: 1, daqui: true };
const balcao: Balcao = { paciente: { id: 'marta', nome: 'Marta Vilela' }, tipo: 'Limpeza', convenio: null, tem_pix: false, preco: null, abertas: [falta], recebidas: [pago], feitos: [] };
const recibo = { id: 'r1', tipo: 'recibo', numero: '2026/00003', paciente_id: 'marta', paciente: 'Marta Vilela', pagador: 'Marta Vilela', pagador_cpf: null, valor: 10_000, pago_em: '2026-12-27', emitido_em: '2026-12-27T13:01:00Z', emitido_por: null, cancelado_em: null, cancelado_motivo: null, refaz: null, refeito_por: null, lancamentos: ['pago'], versao: 1 } satisfies Recibo;

let guardados: Recibo[];
let gravou: { caminho: string; corpo: Record<string, unknown> }[];
let janela: Record<string, unknown> | undefined;

function responde(caminho: string, o?: RequestInit): Response {
  const diz = (v: unknown): Response => new Response(JSON.stringify(v), { headers: { 'content-type': 'application/json' } });
  if (o?.method === 'POST') {
    const corpo = JSON.parse(String(o.body)) as Record<string, unknown>;
    gravou.push({ caminho, corpo });
    if (caminho !== '/recibos') return diz({ id: 'novo', valor: 12_000, versao: 1, falta: null, credito: 0 });
    guardados = [recibo];
    return diz(recibo);
  }
  if (caminho.startsWith('/recibos?')) return diz({ itens: guardados });
  if (caminho.includes('/pagamentos')) return diz({ ano: 2026, pagadores: [], itens: [{ lancamento_id: 'pago', pagador: 'Marta Vilela', cpf: null }] });
  if (caminho.includes('/pdf')) return new Response('%PDF-1.7\n%%EOF');
  return diz(caminho === '/pix' ? null : { itens: [] });
}
const botoes = (dentro: ParentNode = document): HTMLButtonElement[] => [...dentro.querySelectorAll('button')];
/** Acha pelo que a pessoa lê, espera aparecer e toca. */
async function toca(diz: string): Promise<void> {
  const b = await vi.waitUntil(() => botoes().find((x) => !x.disabled && (x.textContent.trim().startsWith(diz) || x.getAttribute('aria-label')?.startsWith(diz))), { timeout: 10_000 });
  b.click();
  flushSync();
}
/** O recibo no papel, por cima da janela de receber. */
const papel = (): Promise<HTMLDialogElement> => vi.waitUntil(() => [...document.querySelectorAll('dialog')].find((d) => d.querySelector('h2')?.textContent === 'Recibo 2026/00003'), { timeout: 10_000 });
const assenta = (): Promise<void> => new Promise((ok) => setTimeout(ok, 60));
const caminhos = (): string[] => gravou.map((g) => g.caminho);
function abre(b: Balcao, inicial?: { outra_vez?: string }): void {
  janela = mount(PopReceber, { target: document.body, props: { compromisso: 'visita', b, de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: () => {}, onmudou: () => {}, inicial } });
  flushSync();
}

// A janela carrega o recibo, o papel e a foto só na hora: com a máquina cheia, isso passa dos cinco segundos de sempre.
vi.setConfig({ testTimeout: 30_000 });
beforeEach(() => {
  guardados = [];
  gravou = [];
  sessao.eu = { permissoes: ['ReceberNoBalcao'], modulos: [], usuario: { id: 'u' } } as unknown as Eu;
  vi.stubGlobal('fetch', async (c: string, o?: RequestInit) => responde(c.replace('/api/v1', ''), o));
  vi.stubGlobal('print', () => {});
  vi.stubGlobal('open', () => null);
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('o botão de receber fica no pé da janela, fora do que rola, e envia o mesmo formulário', async () => {
  abre(balcao);
  const b = botoes().find((x) => x.textContent.trim().startsWith('Receber'))!;
  expect(b.closest('.miolo'), 'no celular ele ficava abaixo da conta inteira').toBeNull();
  await toca('Débito');
  await toca('Receber');
  await vi.waitUntil(() => gravou.length, { timeout: 5_000 });
});

it('cadastrar a chave Pix abre por cima, e quem recebia continua recebendo', async () => {
  sessao.eu = { permissoes: ['ReceberNoBalcao', 'ConfigurarFaturamento'], modulos: [], usuario: { id: 'u' }, clinica: { nome: 'Clínica Boa Vista' } } as unknown as Eu;
  const aqui = location.pathname;
  abre(balcao);
  await toca('Pix');
  await toca('Cadastrar a chave');
  await vi.waitUntil(() => [...document.querySelectorAll('h2')].some((h) => h.textContent === 'Receber por Pix'), { timeout: 10_000 });
  expect(location.pathname).toBe(aqui);
  expect(document.querySelectorAll('a[href="/clinica"]').length).toBe(0);
  expect(botoes().some((b) => b.textContent.trim().startsWith('Vi o Pix cair, receber')), 'o recebimento continua aberto').toBe(true);
});

describe('faltam R$ 120, a forma já está escolhida, e a pessoa mexe no recibo dos R$ 100 que entraram', () => {
  beforeEach(async () => {
    abre(balcao);
    await toca('Pix');
  });
  it('tocar no recibo guardado abre o recibo, e nada nele recebe', async () => {
    guardados = [recibo];
    await toca('Recibo de Limpeza');
    await toca('Recibo 2026/00003');
    await assenta();
    expect(caminhos()).toEqual([]);
    const p = await papel();
    // Imprimir, guardar, trocar de via e fechar também são toques em cima da janela de receber.
    await vi.waitUntil(() => botoes(p).every((b) => !b.disabled), { timeout: 10_000 });
    expect(botoes(p).length).toBeGreaterThan(2);
    for (const b of botoes(p)) b.click();
    await assenta();
    expect(caminhos()).toEqual([]);
  });
  it('dar recibo só faz o recibo', async () => {
    await toca('Recibo de Limpeza');
    await toca('Dar recibo');
    await assenta();
    expect(caminhos()).toEqual(['/recibos']);
    await papel();
    expect(gravou[0]!.corpo.lancamentos).toEqual(['pago']);
  });
  it('dar recibo no nome de outra pessoa, até o fim, só faz o recibo', async () => {
    await toca('Recibo de Limpeza');
    await toca('Outra pessoa pagou');
    await assenta();
    expect(caminhos()).toEqual([]);
    const nome = document.querySelector<HTMLInputElement>('input[maxlength="160"]')!;
    nome.value = 'Rui Vilela';
    nome.dispatchEvent(new Event('input', { bubbles: true }));
    flushSync();
    await toca('Dar recibo');
    await assenta();
    expect(caminhos()).toEqual(['/recibos']);
    await papel();
    expect(gravou[0]!.corpo.pagador).toEqual({ nome: 'Rui Vilela' });
  });
  it('hoje não pede toque nenhum, e o dinheiro de ontem vai com o dia dele', async () => {
    expect(document.body.textContent).toContain('Conta no caixa de hoje.');
    await toca('Entrou outro dia');
    await toca('Ontem');
    expect(document.body.textContent).toContain('Conta no caixa de ontem.');
    await toca('Vi o Pix cair, receber');
    await vi.waitUntil(() => gravou.length);
    expect(gravou[0]!.corpo.dia).toBe(somaDias(sessao.hoje, -1));
  });
  it('quem recebe é o botão Receber, uma vez só', async () => {
    await toca('Vi o Pix cair, receber');
    await vi.waitUntil(() => document.body.textContent.includes('recebidos'));
    expect(gravou.map((g) => [g.caminho, g.corpo.valor, g.corpo.forma, g.corpo.dia])).toEqual([['/balcao/visita', 12_000, 'pix', undefined]]);
  });
});
it('com nada em aberto, abrir o recibo não manda um recebimento vazio', async () => {
  guardados = [recibo];
  abre({ ...balcao, abertas: [] });
  await toca('Recibo de Limpeza');
  await toca('Recibo 2026/00003');
  await assenta();
  expect(caminhos()).toEqual([]);
  await papel();
});
it('o que foi devolvido não se cobra sozinho: só quando alguém escolhe', async () => {
  abre({ ...balcao, abertas: [], recebidas: [], devolvidos: [{ id: 'd1', nome: 'Limpeza', valor: 12_000, dia: '2026-12-27' }] });
  expect(document.body.textContent).toContain('Nada em aberto.');
  expect(botoes().some((b) => b.textContent.trim().startsWith('Receber R$'))).toBe(false);
  await toca('Cobrar Limpeza de novo');
  await toca('Dinheiro');
  await toca('Receber R$');
  await vi.waitUntil(() => gravou.length === 1);
  expect(gravou[0]!.corpo).toMatchObject({ valor: 12_000, feitos: ['d1'] });
});
it('cobrar de novo pela ficha já abre com o atendimento marcado', async () => {
  abre({ ...balcao, abertas: [], recebidas: [], devolvidos: [{ id: 'd1', nome: 'Limpeza', valor: 12_000, dia: '2026-12-27' }] }, { outra_vez: 'd1' });
  await toca('Dinheiro');
  await toca('Receber R$');
  await vi.waitUntil(() => gravou.length === 1);
  expect(gravou[0]!.corpo).toMatchObject({ valor: 12_000, feitos: ['d1'] });
});
