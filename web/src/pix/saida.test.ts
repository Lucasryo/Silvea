// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import type { Aberta, Balcao } from './chave';
import Saiu from '../painel/Saiu.svelte';
import FaltaReceber from './FaltaReceber.svelte';
import PopReceber from './PopReceber.svelte';

const aberta: Aberta = { id: 'conta', descricao: 'Consulta', valor: 40_000, vence_em: '2026-12-27', atrasado: false, parcela: null, parcelas: null, versao: 1, daqui: true };
const balcao = (mais: Partial<Balcao> = {}): Balcao => ({ paciente: { id: 'p1', nome: 'Nair Coelho' }, tipo: 'Consulta', convenio: null, tem_pix: true, preco: null, abertas: [aberta], recebidas: [], feitos: [], ...mais });
const codigo = { codigo: '000201', qr: { lado: 1, traco: 'M0 0' }, valor: 40_000, nome: 'Clínica', marca: '', sozinho: false };

let pediu: string[];
let gravou: { caminho: string; corpo: Record<string, unknown> }[];
let sairam: unknown[];
let janela: Record<string, unknown> | undefined;
const texto = (): string => document.body.textContent;
const botao = (diz: string): HTMLButtonElement | undefined => [...document.querySelectorAll('button')].find((b) => !b.disabled && b.textContent.trim().startsWith(diz));
async function toca(diz: string): Promise<void> {
  (await vi.waitUntil(() => botao(diz), { timeout: 10_000 })).click();
  flushSync();
}
function abre(b: Balcao): void {
  janela = mount(PopReceber, { target: document.body, props: { compromisso: 'visita', b, de: { x: 0, y: 0, w: 0, h: 0 }, onfecha: () => {}, onmudou: () => {} } });
  flushSync();
}
vi.setConfig({ testTimeout: 30_000 });
beforeEach(() => {
  [pediu, gravou, sairam] = [[], [], []];
  sessao.eu = { permissoes: ['ReceberNoBalcao', 'EditarFinanceiro'], modulos: [], usuario: { id: 'u' }, clinica: { fuso: 'America/Sao_Paulo' } } as unknown as Eu;
  vi.stubGlobal('fetch', async (c: string, o?: RequestInit) => {
    const caminho = c.replace('/api/v1', '');
    const diz = (v: unknown): Response => new Response(JSON.stringify(v), { headers: { 'content-type': 'application/json' } });
    if (o?.method === 'POST') {
      gravou.push({ caminho, corpo: JSON.parse(String(o.body)) as Record<string, unknown> });
      return diz({ id: 'nova', valor: 40_000, versao: 1, falta: null, credito: 0 });
    }
    pediu.push(caminho);
    if (caminho.endsWith('/pix')) return diz(codigo);
    if (caminho === '/balcao/saida') return diz({ itens: sairam });
    // A conta de um horário só vem inteira, e a de quem acabou de pagar vem sem nada aberto.
    if (caminho.startsWith('/balcao/')) return diz(balcao({ abertas: [] }));
    return diz({ itens: [], pagadores: [] });
  });
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('a conta que já existe mostra o código ao escolher Pix, sem outro toque e sem gravar nada', async () => {
  abre(balcao());
  await toca('Pix');
  await vi.waitUntil(() => document.querySelector('svg[role=img]'), { timeout: 10_000 });
  expect(gravou).toEqual([]);
  // Mudar de ideia volta às contas, com a mesma marcada: não nasce outra.
  await toca('Receber outro valor');
  expect(document.querySelectorAll<HTMLInputElement>('input[type=checkbox]:checked')).toHaveLength(1);
  expect(botao('Mostrar o QR')).toBeTruthy();
});
it('o preço de quem ainda não foi atendido espera o toque, porque o código cria a conta', async () => {
  abre(balcao({ abertas: [], preco: 40_000 }));
  await toca('Pix');
  await vi.waitUntil(() => botao('Mostrar o QR'));
  expect(gravou).toEqual([]);
});
it('com duas contas marcadas, o código espera a pessoa dizer qual', async () => {
  abre(balcao({ abertas: [aberta, { ...aberta, id: 'outra', descricao: 'Limpeza' }] }));
  await toca('Pix');
  await vi.waitUntil(() => botao('QR de Limpeza'));
  expect(pediu.filter((c) => c.endsWith('/pix'))).toEqual([]);
});
it('quem cuida do dinheiro dá o desconto ali mesmo, e quem só recebe não vê o botão', async () => {
  abre(balcao());
  expect(botao('Dar desconto')).toBeTruthy();
  await toca('Dar desconto');
  await toca('10%');
  await vi.waitUntil(() => /R\$\s360/.test(texto()));
  await unmount(janela!);
  document.body.innerHTML = '';
  sessao.eu = { ...sessao.eu!, permissoes: ['ReceberNoBalcao'] };
  abre(balcao());
  expect(botao('Dar desconto')).toBeUndefined();
  expect(gravou).toEqual([]);
});
it('quem terminou e não pagou aparece com o valor, e quem está quite não', async () => {
  const saiu = (id: string, conta: Balcao): unknown => ({ id, profissional_id: 'x', terminou_em: '2026-12-27T13:00:00Z', conta });
  sairam = [saiu('v1', balcao()), saiu('v2', balcao({ paciente: { id: 'p2', nome: 'Caio Prado' }, abertas: [] }))];
  janela = mount(FaltaReceber, { target: document.body, props: {} });
  await vi.waitUntil(() => texto().includes('Nair Coelho'));
  expect(texto()).toMatch(/Receber R\$\s400/);
  expect(texto()).toContain('Saiu às 10:00');
  expect(texto()).not.toContain('Caio Prado');
});
it('a última pessoa a pagar some da lista, e o recibo dela continua na tela', async () => {
  sairam = [{ id: 'v1', profissional_id: 'x', terminou_em: '2026-12-27T13:00:00Z', conta: balcao() }];
  janela = mount(Saiu, { target: document.body, props: { onabre: () => {} } });
  await toca('Receber R$');
  await toca('Dinheiro');
  sairam = [];
  const recebe = await vi.waitUntil(() => [...document.querySelectorAll<HTMLButtonElement>('dialog button')].find((b) => !b.disabled && b.textContent.trim().startsWith('Receber R$')), { timeout: 10_000 });
  recebe.click();
  await vi.waitUntil(() => gravou.length && !texto().includes('Saiu às'), { timeout: 10_000 });
  expect(texto()).toMatch(/400 recebidos/);
});
