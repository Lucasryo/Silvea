// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { rota } from '../nucleo/rota.svelte';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Clinica, Eu } from '../nucleo/tipos';
import Catalogo from './Catalogo.svelte';
import { MUDA_COM } from './previas.svelte';

/** O catálogo só pede o que está na tela, e o aviso só refaz na hora o que ele pode ter mudado. Aqui se conta cada pedido. */
const IDS = ['atendimentos', 'tipos', 'faltas', 'cancelamentos', 'espera', 'recebido', 'movimento', 'saidas', 'a_receber', 'devolucoes', 'estornos', 'producao', 'margem', 'convenios', 'orcamentos', 'receita_saude', 'novos', 'sumidos', 'opiniao', 'estoque', 'equipe'];
const DINHEIRO = IDS.slice(5, 16);
/** O mês até hoje e o mesmo pedaço do mês anterior. */
const AGORA = 'de=2026-12-01&ate=2026-12-21';
const ANTES = 'de=2026-11-01&ate=2026-11-21';

let caso = 0;
let pediu: string[];
/** Com ele ligado, cada resposta espera o teste soltar. */
let presos: Map<string, () => void> | undefined;
let vale: number;
let naTela: Set<string>;
let olho: (() => void) | undefined;
let peca: Record<string, unknown> | undefined;

const de = (id: string, p = AGORA): string => `${id}?${p}`;
const daqui = (): string[] => pediu.splice(0);
const OS_DOIS = (ids: string[]): string[] => ids.flatMap((id) => [de(id), de(id, ANTES)]).sort();
/** Deixa andar o que está no caminho: respostas e esperas curtas. */
const assenta = async (ms = 50): Promise<void> => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
  await vi.advanceTimersByTimeAsync(ms);
};
const mostra = async (ids: string[]): Promise<void> => {
  naTela = new Set(ids);
  olho?.();
  await assenta();
};
const avisa = async (tipo: string): Promise<void> => {
  for (const f of ouvintes.get(tipo === 'recarregue' ? tipo : 'mudou') ?? []) f({ tipo, id: 'x', versao: 1 });
  await assenta(800);
};
const ouvintes = new Map<string, Set<(d: unknown) => void>>();
const numero = (id: string): string | undefined => document.querySelector<HTMLElement>(`a[href^="/relatorios/${id}"] strong`)?.textContent;

const abre = async (ids: string[]): Promise<void> => {
  naTela = new Set(ids);
  peca = mount(Catalogo, { target: document.body });
  await assenta();
  await assenta();
};
const fecha = async (): Promise<void> => {
  if (peca) await unmount(peca);
  peca = undefined;
};

beforeEach(() => {
  // O guardado é da sessão inteira: cada caso começa dez minutos depois, com tudo vencido.
  vi.useFakeTimers({ now: Date.parse('2026-12-21T13:20:00Z') + 600_000 * ++caso });
  sessao.agora = Date.now();
  pediu = [];
  presos = undefined;
  vale = 1000;
  ouvintes.clear();
  vi.spyOn(aoVivo, 'ouve').mockImplementation((t, f) => {
    if (!ouvintes.has(t)) ouvintes.set(t, new Set());
    ouvintes.get(t)!.add(f);
    return () => ouvintes.get(t)!.delete(f);
  });
  vi.stubGlobal('IntersectionObserver', class {
    #alvos = new Set<Element>();
    constructor(f: (l: { target: Element; isIntersecting: boolean }[]) => void) {
      olho = () => f([...this.#alvos].map((target) => ({ target, isIntersecting: [...naTela].some((id) => target.contains(document.querySelector(`a[href^="/relatorios/${id}"]`))) })));
    }
    observe(e: Element): void { this.#alvos.add(e); setTimeout(() => olho?.(), 1); }
    unobserve(e: Element): void { this.#alvos.delete(e); }
    disconnect(): void { this.#alvos.clear(); }
  });
  vi.stubGlobal('fetch', async (alvo: string, o?: RequestInit) => {
    const c = String(alvo).replace('/api/v1/', '');
    const diz = (v: unknown): Response => new Response(JSON.stringify(v), { headers: { 'content-type': 'application/json' } });
    if (c === 'relatorios') return diz({ itens: IDS.map((id) => ({ id, grupo: 'Todos', nome: `Nome ${id}`, diz: 'Diz', por_profissional: false })) });
    pediu.push(c.replace('relatorios/', ''));
    if (c.startsWith('repasses/regras')) return diz({ itens: [{ id: 'r' }], cursor: null });
    if (c.startsWith('repasses')) return diz({ fechado: null });
    const valor = vale;
    await new Promise<void>((ok, nao) => {
      const nome = c.replace('relatorios/', '');
      o?.signal?.addEventListener('abort', () => nao(new DOMException('', 'AbortError')));
      if (presos) presos.set(nome, ok); else setTimeout(ok, 5);
    });
    return diz({ id: c.split(/[/?]/)[1], nome: 'x', de: '', ate: '', colunas: [{ nome: 'Forma', tipo: 'texto' }, { nome: 'Recebido', tipo: 'dinheiro' }], linhas: [['Pix', valor]], total: [null, valor], cortada: false, definicoes: [] });
  });
  sessao.clinica = { id: 'lumiar', fuso: 'America/Sao_Paulo' } as unknown as Clinica;
  sessao.eu = { usuario: { id: 'u' }, permissoes: ['VerFinanceiro', 'VerAgenda'], modulos: ['repasses', 'margem'], areas: ['medica'], area: 'medica' } as unknown as Eu;
  rota.vai('/relatorios/lista');
});
afterEach(async () => {
  await fecha();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.useRealTimers();
  document.body.innerHTML = '';
});


it('abrir pede só o que está na tela, e rolar pede só o que apareceu', async () => {
  await abre(['atendimentos', 'recebido']);
  expect(daqui().sort()).toEqual(OS_DOIS(['atendimentos', 'recebido']));
  await mostra(['recebido', 'saidas']);
  expect(daqui().sort()).toEqual(OS_DOIS(['saidas']));
  await mostra(['atendimentos', 'recebido']);
  expect(daqui()).toEqual([]);
});

it('o que saiu da tela sai da fila, e o que já estava no caminho chega', async () => {
  presos = new Map();
  await abre(['atendimentos', 'tipos', 'faltas', 'espera']);
  expect(daqui()).toEqual(['atendimentos', 'tipos', 'faltas'].map((x) => de(x)));
  await mostra(['sumidos']);
  for (const f of presos.values()) f();
  presos = undefined;
  await assenta();
  expect(daqui().sort()).toEqual(OS_DOIS(['sumidos']));
  await mostra(['atendimentos']);
  expect(daqui()).toEqual([de('atendimentos', ANTES)]);
});

it('o pagamento refaz na hora só o dinheiro, e o resto da tela em dois minutos, uma vez só', async () => {
  const tela = IDS.filter((id) => id !== 'margem');
  await abre(tela);
  expect(daqui()).toHaveLength(40);
  vale = 2000;
  await avisa('caixa');
  expect(daqui().sort()).toEqual([...DINHEIRO.filter((id) => id !== 'margem'), 'equipe'].map((x) => de(x)).sort());
  expect(numero('recebido')).toBe('R$\u00a020');
  await avisa('opiniao');
  expect(daqui().sort()).toEqual([de('equipe'), de('opiniao')]);
  await avisa('estoque');
  expect(daqui().sort()).toEqual([de('equipe'), de('estoque')]);
  await assenta(70_000);
  // Nada do que mudou se perde: agenda, pacientes e a comparação de todos. O que já veio depois do último aviso não volta.
  const resto = daqui();
  expect(resto).toHaveLength(new Set(resto).size);
  expect(resto).toEqual(expect.arrayContaining([de('atendimentos'), de('sumidos'), ...tela.map((x) => de(x, ANTES))]));
  expect(numero('atendimentos')).toBe('R$\u00a020');
  await assenta(300_000);
  expect(daqui()).toEqual([]);
});

it('dez pagamentos em dois minutos custam menos do que quatro custavam', async () => {
  await abre(IDS);
  await assenta();
  daqui();
  for (let i = 0; i < 10; i++) {
    await avisa('caixa');
    await assenta(5_000);
  }
  await assenta(130_000);
  // Cada um refaz os 12 que mudam com ele, e o resto dá uma volta só. Antes eram 42 por aviso.
  expect(daqui().length).toBeLessThan(4 * 42);
});

it('aviso com o pedido no caminho: a resposta de antes não fica na tela', async () => {
  presos = new Map();
  await abre(['recebido']);
  const velha = presos.get(de('recebido'))!;
  vale = 3000;
  await avisa('caixa');
  velha();
  presos.get(de('recebido'))!();
  await assenta();
  expect(daqui().filter((x) => x === de('recebido'))).toHaveLength(2);
  expect(numero('recebido')).toBe('R$\u00a030');
});

it('o que mudou fora da tela se pede quando aparece, e quem sai e volta não vê o de antes do aviso', async () => {
  await abre(['recebido', 'atendimentos']);
  await mostra(['atendimentos']);
  daqui();
  await avisa('caixa');
  expect(daqui()).toEqual([]);
  await mostra(['recebido', 'atendimentos']);
  expect(daqui()).toEqual([de('recebido')]);
  await fecha();
  await abre(['recebido', 'atendimentos']);
  expect(daqui().sort()).toEqual([...OS_DOIS(['atendimentos']), de('recebido', ANTES)].sort());
});

it('o fio caiu e voltou: refaz tudo o que está na tela', async () => {
  await abre(['recebido', 'atendimentos']);
  daqui();
  await avisa('recarregue');
  expect(daqui().sort()).toEqual(OS_DOIS(['recebido', 'atendimentos']));
});

it('o mês da margem não segura os outros, e sem ela na tela nem se procura', async () => {
  await abre(['recebido']);
  expect(daqui().some((x) => x.startsWith('repasses'))).toBe(false);
  await mostra(['margem', 'recebido', 'saidas']);
  await assenta();
  const v = daqui();
  expect(v.filter((x) => x.startsWith('repasses?'))).toHaveLength(3);
  expect(v.indexOf(de('saidas'))).toBeLessThan(v.indexOf('repasses?mes=2026-09'));
  expect(v.filter((x) => x.startsWith('margem?de=2026-11-01&ate=2026-11-30'))).toHaveLength(1);
  expect(v.some((x) => x.startsWith(de('margem')))).toBe(false);
});

it('todo relatório do mapa existe no servidor', () => {
  const rs = readFileSync('../servidor/crates/relatorios/src/modelos.rs', 'utf8');
  const ha = [...rs.matchAll(/^ {8}id: "(\w+)"/gm)].map((m) => m[1]);
  expect(ha.length).toBeGreaterThan(20);
  expect(Object.keys(MUDA_COM).filter((id) => !ha.includes(id))).toEqual([]);
});
