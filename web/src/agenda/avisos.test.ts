// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { aoVivo, sessao } from '../nucleo/sessao.svelte';
import type { Compromisso, Eu } from '../nucleo/tipos';
import { saida } from '../pix/saida.svelte';
import Encostados from './Encostados.svelte';
import { agenda } from './estado.svelte';
import { vagas } from './vagas.svelte';

/** O que uma tela pede ao servidor quando a clínica inteira mexe na agenda. O que pode mudar a lista relê; o resto não. */
const MIN = 60_000;
const AGORA = Date.parse('2026-12-21T13:20:00Z');
const as = (min: number): string => new Date(AGORA + min * MIN).toISOString().replace('.000Z', 'Z');
const h = (id: string, min: number, mais: Partial<Compromisso> = {}): Compromisso =>
  ({ id, paciente: { id: `p-${id}`, nome: `Pessoa ${id}` }, profissional_id: 'marina', sala_id: null, tipo_id: 'consulta', inicio: as(min), fim: as(min + 30), situacao: 'marcado', encaixe: false, nota: null, versao: 1, ...mais }) as Compromisso;
const vaga = (id: string, min: number): unknown => ({ id, profissional_id: 'marina', sala_id: null, inicio: as(min), fim: as(min + 30), criada_em: as(0), versao: 1, de: { compromisso_id: 'saiu', paciente_id: 'x', nome: 'Quem saiu', tipo_id: 'consulta', desmarcou: true }, dono: null, chamados: [] });
const conta = (id: string): unknown => ({ id, profissional_id: 'marina', terminou_em: as(-10), conta: { paciente: { id: `p-${id}`, nome: `Pessoa ${id}` }, tipo: 'Consulta', convenio: null, preco: null, abertas: [{ id: `c-${id}`, valor: 100, vence_em: '2026-12-21', atrasado: false, daqui: true }], recebidas: [], feitos: [] } });

let pediu: string[];
let abertas: unknown[];
let sairam: unknown[];
let marcados: Compromisso[];
let falha: boolean;
/** Segura as respostas até o teste soltar. */
let segura: Promise<void> | null;
let ouve: Map<string, (e: { data: string }) => void>;
let janela: Record<string, unknown>;
let para: () => void;
const avisa = (tipo: string, d: unknown): void => ouve.get(tipo)!({ data: JSON.stringify(d) });
const muda = (c: Compromisso): void => avisa('compromisso', c);
const passa = async (ms = 1100): Promise<void> => {
  await vi.advanceTimersByTimeAsync(ms);
  flushSync();
};
const vezes = (parte: string): number => pediu.filter((u) => u.includes(parte)).length;
const LONGE = 'ate=2027-01-25';

beforeEach(async () => {
  vi.useFakeTimers({ now: AGORA });
  [pediu, abertas, sairam, falha, segura, ouve] = [[], [vaga('v1', 120)], [], false, null, new Map()];
  marcados = Array.from({ length: 20 }, (_, i) => h(`d${i}`, 180 + i * 30, { profissional_id: 'davi' }));
  vi.stubGlobal('EventSource', class {
    onopen: (() => void) | null = null;
    addEventListener(t: string, f: (e: { data: string }) => void): void { ouve.set(t, f); }
    close(): void { /* nada */ }
  });
  vi.stubGlobal('fetch', async (u: string) => {
    const caminho = String(u);
    pediu.push(caminho);
    const r = JSON.stringify(caminho.includes('/agenda/abertas') ? { itens: abertas }
      : caminho.includes('/balcao/saida') ? { itens: sairam }
      : caminho.includes('/agenda?') ? { agora: as(0), profissionais: [{ id: 'marina', curto: 'Marina', tipos: [{ id: 'consulta', duracao_min: 30 }], expediente: [] }], salas: [], tipos: [{ id: 'consulta', nome: 'Consulta', duracao_min: 30 }], bloqueios: [], compromissos: marcados }
      : { itens: [], tipos: [], salas: [] });
    const [ruim, espera] = [falha, segura];
    if (espera) await espera;
    return ruim ? new Response('{"erro":{"codigo":"interno"}}', { status: 400 }) : new Response(r, { status: 200 });
  });
  sessao.agora = AGORA;
  sessao.eu = { usuario: { id: 'bia', profissional_id: null }, permissoes: ['VerAgenda', 'EditarAgenda', 'ReceberNoBalcao'], modulos: [], areas: ['medica'], area: 'medica', clinica: { nome: 'Lumiar', fuso: 'America/Sao_Paulo' } } as unknown as Eu;
  aoVivo.liga();
  // A memória da agenda é uma só para todos os testes.
  agenda.comps.clear();
  agenda.liga();
  void agenda.recarrega();
  vagas.liga();
  para = saida.liga();
  janela = mount(Encostados, { target: document.body, props: {} });
  await passa();
  pediu = [];
});
afterEach(async () => {
  await unmount(janela);
  para();
  vagas.desliga();
  agenda.desliga();
  aoVivo.desliga();
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

it('uma hora cheia: marcar, confirmar, chegar, atender e terminar, com uma vaga aberta na tela', async () => {
  vagas.pop = { id: 'v1', de: undefined };
  await passa();
  pediu = [];
  for (let i = 0; i < 20; i++) {
    let c = h(`d${i}`, 180 + i * 30, { profissional_id: 'davi' });
    muda(h(`n${i}`, 10_000 + i * 30, { profissional_id: 'davi' }));
    await passa(5000);
    for (const situacao of ['confirmado', 'chegou', 'atendimento', 'finalizado'] as const) {
      muda((c = { ...c, situacao, versao: c.versao + 1 }));
      if (situacao === 'finalizado') avisa('mudou', { tipo: 'producao', id: c.id, versao: 1 });
      await passa(5000);
    }
  }
  const n = { avisos: 100, abertas: vezes('/agenda/abertas'), semanas: vezes(LONGE), saida: vezes('/balcao/saida') };
  console.log(JSON.stringify(n));
  // Só a leitura de garantia, uma a cada cinco minutos.
  expect(n.abertas).toBeLessThanOrEqual(2);
  expect(n.semanas).toBe(0);
  expect(n.saida).toBeLessThanOrEqual(40);
});
it('quem entra numa vaga, sai de um lugar, falta ou volta faz a lista se reler', async () => {
  const rele = async (c: Compromisso): Promise<number> => {
    pediu = [];
    muda(c);
    await passa();
    return vezes('/agenda/abertas');
  };
  expect(await rele(h('novo', 130))).toBe(1);
  // Trocar de lugar pode mostrar de novo uma vaga que estava tomada: a tela não a conhece, e pergunta.
  expect(await rele(h('d0', 900, { profissional_id: 'davi', versao: 2 }))).toBe(1);
  expect(await rele(h('d1', 210, { profissional_id: 'davi', versao: 2, situacao: 'faltou' }))).toBe(1);
  expect(await rele(h('d1', 210, { profissional_id: 'davi', versao: 3, situacao: 'marcado' }))).toBe(1);
  // De uma semana que esta tela não leu: não dá para saber de onde saiu.
  expect(await rele(h('longe', 9000, { versao: 4 }))).toBe(1);
  expect(await rele(h('d2', 240, { profissional_id: 'davi', versao: 2, situacao: 'confirmado' }))).toBe(0);
});
it('a própria pessoa mexeu: o aviso que chega antes da resposta não passa por horário parado', async () => {
  let solta = (): void => {};
  segura = new Promise((ok) => (solta = ok));
  void agenda.move('d3', { inicio: as(120), profissional_id: 'marina', sala_id: null });
  await passa(0);
  pediu = [];
  segura = null;
  muda(h('d3', 120, { versao: 2 }));
  await passa();
  expect(vezes('/agenda/abertas')).toBe(1);
  solta();
  await passa();
});
it('aviso no meio de uma leitura, ou depois de uma que falhou, sempre relê', async () => {
  for (const [rota, busca] of [['/agenda/abertas', () => vagas.busca()], ['/balcao/saida', () => saida.busca()]] as const) {
    let solta = (): void => {};
    segura = new Promise((ok) => (solta = ok));
    void busca();
    await passa(0);
    pediu = [];
    segura = null;
    muda(h('d4', 300, { profissional_id: 'davi', versao: agenda.comps.get('d4')!.versao + 1, situacao: 'confirmado' }));
    await passa();
    expect([rota, vezes(rota)]).toEqual([rota, 1]);
    // A resposta velha chega por último e não passa por cima da nova.
    solta();
    await passa(0);
    falha = true;
    void busca();
    await passa();
    falha = false;
    pediu = [];
    muda(h('d4', 300, { profissional_id: 'davi', versao: agenda.comps.get('d4')!.versao + 1, situacao: 'confirmado' }));
    await passa();
    expect([rota, vezes(rota)]).toEqual([rota, 1]);
  }
});
it('a vaga cuja hora passou sai no aviso seguinte, seja qual for', async () => {
  sessao.agora = AGORA + 125 * MIN;
  abertas = [];
  muda(h('d5', 330, { profissional_id: 'davi', versao: 2, situacao: 'confirmado' }));
  await passa();
  expect(vagas.itens).toEqual([]);
});
it('as telas da clínica não perguntam todas no mesmo instante', async () => {
  const quando = async (sorte: number): Promise<number> => {
    vi.spyOn(Math, 'random').mockReturnValue(sorte);
    pediu = [];
    avisa('mudou', { tipo: 'vaga', id: 'v1', versao: 1 });
    for (let ms = 0; ; ms += 10) {
      if (vezes('/agenda/abertas')) return ms;
      await passa(10);
    }
  };
  expect((await quando(0.99)) - (await quando(0))).toBeGreaterThan(400);
  vi.restoreAllMocks();
});
it('desmarcou pelo celular: cada tela relê uma vez, na sua vez, e mostra a vaga nova', async () => {
  abertas = [vaga('v1', 120), { ...(vaga('v2', 360) as object), de: { compromisso_id: 'd6', desmarcou: true } }];
  muda(h('d6', 360, { versao: 2, situacao: 'cancelado', pelo_celular: true }));
  avisa('mudou', { tipo: 'vaga', id: 'v2', versao: 1 });
  await passa(0);
  expect(vezes('/agenda/abertas')).toBe(0);
  await passa();
  expect([vezes('/agenda/abertas'), vagas.nova]).toEqual([1, 'v2']);
});
it('quem cabe na vaga anda com os avisos, sem ler as cinco semanas de novo', async () => {
  marcados = [h('igor', 7 * 1440)];
  vagas.pop = { id: 'v1', de: undefined };
  await passa();
  const nomes = (): string[] => [...document.querySelectorAll('dialog li li b')].map((b) => b.textContent.trim());
  expect(nomes()).toEqual(['Pessoa igor']);
  pediu = [];
  muda(h('selma', 9 * 1440));
  muda(h('igor', 7 * 1440, { versao: 2, situacao: 'cancelado' }));
  // Depois das cinco semanas não entra, como na leitura.
  muda(h('tarde', 60 * 1440));
  await passa();
  expect(nomes()).toEqual(['Pessoa selma']);
  // A vaga chega num objeto novo a cada leitura da lista: não é motivo para ler as semanas.
  await vagas.busca();
  await passa();
  expect(vezes(LONGE)).toBe(0);
  // O fio caiu e voltou, ou a marcação foi desfeita: aí lê, e o que não existe mais sai.
  marcados = [h('caio', 8 * 1440)];
  avisa('recarregue', {});
  await passa();
  expect([vezes(LONGE), nomes()]).toEqual([1, ['Pessoa caio']]);
});
it('o aviso que chega no meio da leitura das cinco semanas não se perde', async () => {
  let solta = (): void => {};
  segura = new Promise((ok) => (solta = ok));
  marcados = [h('igor', 7 * 1440)];
  vagas.pop = { id: 'v1', de: undefined };
  await passa();
  muda(h('igor', 7 * 1440, { versao: 2, situacao: 'cancelado' }));
  await passa();
  solta();
  await passa();
  expect(document.querySelector('dialog')!.textContent).toContain('Ninguém da espera nem dos próximos dias cabe aqui.');
});
it('o que falta receber só se relê por quem terminou e por quem já está na lista', async () => {
  sairam = [conta('ana')];
  muda(h('ana', -40, { versao: 5, situacao: 'finalizado' }));
  await passa();
  expect(saida.itens).toHaveLength(1);
  pediu = [];
  muda(h('outro', 9000));
  muda(h('d7', 390, { profissional_id: 'davi', versao: 2, situacao: 'atendimento' }));
  await passa();
  expect(vezes('/balcao/saida')).toBe(0);
  // Voltou atrás: sai da lista. A outra visita da mesma pessoa também conta, porque a sessão volta ao pacote.
  sairam = [];
  muda(h('ana2', -80, { versao: 6, situacao: 'atendimento', paciente: { id: 'p-ana', nome: 'Pessoa ana' } }));
  await passa();
  expect([vezes('/balcao/saida'), saida.itens]).toEqual([1, []]);
  // Virou o dia: a lista de ontem não fica na tela.
  sessao.agora = AGORA + 1440 * MIN;
  muda(h('amanha', 1500));
  await passa();
  expect(vezes('/balcao/saida')).toBe(2);
});
it('a semana que saiu da tela guarda o horário de antes: se ele pulou um aviso, a lista se relê', async () => {
  // Mudou enquanto esta tela estava sem rede, e a mudança foi desfeita depois: o lugar é o mesmo de antes, e a vaga não é.
  muda(h('d8', 120, { versao: 4 }));
  await passa();
  muda(h('d8', 120, { versao: 6, situacao: 'confirmado' }));
  pediu = [];
  await passa();
  expect(vezes('/agenda/abertas')).toBe(1);
});
it('desmarcou pelo celular no meio de uma leitura: a vaga nova aparece mesmo assim', async () => {
  let solta = (): void => {};
  segura = new Promise((ok) => (solta = ok));
  void vagas.busca();
  await passa(0);
  segura = null;
  abertas = [vaga('v1', 120), { ...(vaga('v2', 360) as object), de: { compromisso_id: 'd6', desmarcou: true } }];
  muda(h('d6', 360, { versao: 2, situacao: 'cancelado', pelo_celular: true }));
  // A leitura velha responde sem a vaga, antes da vez desta tela.
  solta();
  await passa();
  expect(vagas.nova).toBe('v2');
});
it('o que muda sem aviso próprio aparece em poucos minutos, com uma leitura só', async () => {
  sairam = [conta('ana')];
  abertas = [];
  for (let i = 0; i < 5; i++) {
    muda(h('d9', 450, { profissional_id: 'davi', versao: i + 2, situacao: i % 2 ? 'marcado' : 'confirmado' }));
    await passa(10_000);
  }
  expect([vezes('/balcao/saida'), vezes('/agenda/abertas')]).toEqual([0, 0]);
  await passa(6 * MIN);
  expect([vezes('/balcao/saida'), vezes('/agenda/abertas')]).toEqual([1, 1]);
  expect([saida.itens.length, vagas.itens]).toEqual([1, []]);
  await passa(30 * MIN);
  expect([vezes('/balcao/saida'), vezes('/agenda/abertas')]).toEqual([1, 1]);
});
it('sem vaga na lista, refazer uma mudança mostra a vaga que volta', async () => {
  abertas = [];
  await vagas.busca();
  pediu = [];
  muda(h('d8', 420, { profissional_id: 'davi', versao: 2, situacao: 'confirmado' }));
  await passa(6 * MIN);
  expect(vezes('/agenda/abertas')).toBe(0);
  abertas = [vaga('v3', 420)];
  muda(h('d8', 900, { profissional_id: 'davi', versao: 3, situacao: 'confirmado' }));
  await passa();
  expect(vagas.itens).toHaveLength(1);
});
it('as fichas passaram para outro convênio: o que falta receber se relê', async () => {
  avisa('mudou', { tipo: 'convenio', id: 'c1', versao: 1 });
  await passa();
  expect(vezes('/balcao/saida')).toBe(1);
});
