// @vitest-environment happy-dom
import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import MeuRegistro from '../cadastro/MeuRegistro.svelte';
import { pedidos } from '../nucleo/pedidos.svelte';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import Receita from '../telas/Receita.svelte';
import PopPessoa from './PopPessoa.svelte';

/** O registro do médico convidado: pedido no convite, ou posto por ele mesmo onde faz falta. */
const GERENTE = { permissoes: ['GerenciarUsuarios', 'GerenciarEquipe'], modulos: [], areas: ['medica'], usuario: { id: 'g', nome: 'Sofia Lins', cargo: 'Gerencia' }, clinica: { id: 'c', nome: 'Clínica', fuso: 'America/Sao_Paulo' } } as unknown as Eu;
const SONIA = { ...GERENTE, permissoes: ['VerAgenda', 'VerProntuario', 'Prescrever'], usuario: { id: 's', nome: 'Dra. Sônia Prado', cargo: 'Profissional', profissional_id: null, tem_pin: true, tem_conselho: false } } as unknown as Eu;
let janela: Record<string, unknown> | undefined;
let gravou: { caminho: string; corpo: Record<string, unknown> }[];
let eu: Eu;
function abre<P extends Record<string, unknown>>(C: Component<P>, props: P): void {
  janela = mount(C, { target: document.body, props });
  flushSync();
}
const de = { x: 0, y: 0, w: 0, h: 0 };
const botao = (t: string): HTMLButtonElement => [...document.querySelectorAll('button')].find((b) => b.textContent.trim().startsWith(t))!;
const campo = (t: string): HTMLInputElement => [...document.querySelectorAll('label')].find((l) => l.textContent.includes(t))!.querySelector('input')!;
function escreve(c: HTMLInputElement, t: string): void {
  c.value = t;
  c.dispatchEvent(new Event('input', { bubbles: true }));
  flushSync();
}
const envia = (): void => {
  document.querySelector('form')!.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }));
  flushSync();
};
beforeEach(() => {
  gravou = [];
  eu = GERENTE;
  sessao.eu = eu;
  sessao.clinica = eu.clinica;
  vi.stubGlobal('fetch', async (c: string, o?: RequestInit) => {
    const caminho = c.replace('/api/v1', '');
    if (o?.method && o.method !== 'GET') gravou.push({ caminho, corpo: JSON.parse(String(o.body ?? '{}')) as Record<string, unknown> });
    const v = caminho === '/eu' ? eu : caminho === '/equipe' ? { id: 'n', nome: 'Dra. Sônia Prado', email: 'sonia@exemplo.com', cargo: 'Profissional', mais: [], menos: [], permissoes: [], ativo: true, falta_registro: true } : caminho === '/receitas' ? { id: 'r1', versao: 1, situacao: 'rascunho', criada_em: '2026-12-21T13:20:00Z', itens: [], avisos: [], paciente: { id: 'nair', nome: 'Nair Coelho' }, profissional: { id: 'p1', nome: 'Dra. Sônia Prado' } } : { itens: [] };
    return new Response(JSON.stringify(v), { headers: { 'content-type': 'application/json' } });
  });
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  document.body.innerHTML = '';
  pedidos.receita = null;
  vi.unstubAllGlobals();
});

describe('o convite de quem atende', () => {
  const convida = (): ReturnType<typeof vi.fn> => {
    const pronto = vi.fn();
    abre(PopPessoa as unknown as Component<Record<string, unknown>>, { de, onfecha: () => {}, onpronto: pronto });
    escreve(campo('Nome'), 'Dra. Sônia Prado');
    escreve(campo('E-mail'), 'sonia@exemplo.com');
    botao('Quem atende').click();
    flushSync();
    return pronto;
  };
  it('pede o registro, e em branco não passa calado', () => {
    convida();
    envia();
    expect(document.querySelector('[role="alert"]')?.textContent).toContain('Escreva o registro no conselho');
    expect(gravou).toEqual([]);
  });
  it('ou fica combinado que ela preenche ao entrar, e ninguém pergunta de novo', async () => {
    const pronto = convida();
    campo('Ela preenche ao entrar').click();
    flushSync();
    envia();
    await vi.waitUntil(() => pronto.mock.calls.length, { timeout: 5_000 });
    expect(pronto.mock.calls[0]!.slice(1)).toEqual([undefined, true]);
    expect(gravou.map((g) => g.caminho)).toEqual(['/equipe']);
  });
});

it('ela põe o próprio registro, e a agenda dela nasce', async () => {
  eu = SONIA;
  sessao.eu = eu;
  abre(MeuRegistro as unknown as Component<Record<string, unknown>>, {});
  escreve(document.querySelector('input')!, 'CRM-PE-21345');
  envia();
  await vi.waitUntil(() => gravou.length, { timeout: 5_000 });
  expect(gravou[0]).toEqual({ caminho: '/meu-registro', corpo: { conselho: 'CRM', numero: '21345', uf: 'PE' } });
});

it('ao receitar sem registro, ele se põe ali mesmo, e a receita pedida segue depois', async () => {
  eu = SONIA;
  sessao.eu = eu;
  rota.vai('/receita');
  pedidos.receita = { paciente: { id: 'nair', nome: 'Nair Coelho' }, atendimento_id: null };
  abre(Receita as unknown as Component<Record<string, unknown>>, {});
  const c = await vi.waitUntil(() => document.querySelector<HTMLInputElement>('input[aria-label="O seu registro no conselho"]'), { timeout: 10_000 });
  expect(document.body.textContent).not.toMatch(/não está ligado/);
  expect(gravou, 'a receita não nasce antes').toEqual([]);
  escreve(c, 'CRM 21345 PE');
  eu = { ...SONIA, usuario: { ...SONIA.usuario, profissional_id: 'p1', tem_conselho: undefined } } as unknown as Eu;
  envia();
  await vi.waitUntil(() => gravou.some((g) => g.caminho === '/receitas'), { timeout: 10_000 });
  expect(gravou.map((g) => g.caminho)).toEqual(['/meu-registro', '/receitas']);
  expect(document.querySelector('input[aria-label="O seu registro no conselho"]')).toBeNull();
});
