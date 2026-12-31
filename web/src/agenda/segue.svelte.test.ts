// @vitest-environment happy-dom
import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import { instante, segunda, somaDias } from '../nucleo/tempo';
import type { Compromisso, Eu } from '../nucleo/tipos';
import { agenda } from './estado.svelte';
import { segueAgenda } from './segue.svelte';
import { vagas } from './vagas.svelte';
import { visao } from './visao.svelte';

const eu = (permissoes: string[]): Eu => ({ usuario: { id: 'bia', profissional_id: null }, permissoes, modulos: [], areas: ['medica'], area: 'medica' }) as unknown as Eu;
const VAZIA = { profissionais: [], salas: [], tipos: [], compromissos: [], bloqueios: [] };
let pediu: string[];
let solta: () => void;
/** Quantas vezes a semana de hoje foi pedida com a memória ainda vazia. */
let aoAbrir: number | undefined;
const respira = (): Promise<void> => new Promise((ok) => setTimeout(ok, 5));
const rele = async (permissoes: string[]): Promise<void> => {
  sessao.eu = eu(permissoes);
  flushSync();
  await respira();
};
const semana = (dia: string): string => `/agenda?de=${segunda(dia)}`;
const deHoje = (): number => pediu.filter((u) => u.includes(semana(sessao.hoje))).length;
const leu = (dia: string): boolean => pediu.some((u) => u.includes(semana(dia)));

beforeEach(async () => {
  pediu = [];
  vi.stubGlobal('fetch', async (u: string) => {
    pediu.push(String(u));
    return new Response(JSON.stringify(String(u).includes('/agenda?') ? { ...VAZIA, agora: new Date(sessao.agora).toISOString() } : { itens: [{ id: 'v1' }] }), { status: 200 });
  });
  sessao.eu = eu(['VerAgenda', 'EditarAgenda']);
  solta = $effect.root(() => segueAgenda());
  flushSync();
  await respira();
  aoAbrir ??= deHoje();
});
afterEach(() => {
  solta();
  vi.unstubAllGlobals();
});

it('reler a sessão com os mesmos acessos não troca a semana aberta nem tira a vaga da mão', async () => {
  const longe = somaDias(sessao.hoje, 21);
  await agenda.mostra(longe);
  vagas.nova = 'v1';
  vagas.pop = { id: 'v1', de: undefined };
  pediu = [];
  // É o que acontece depois de desfazer qualquer passo: chega a mesma sessão, num objeto novo.
  await rele(['VerAgenda', 'EditarAgenda']);
  expect(pediu).toEqual([]);
  expect([vagas.nova, vagas.pop]).toEqual(['v1', { id: 'v1', de: undefined }]);
  await agenda.recarrega();
  expect([leu(longe), leu(sessao.hoje)]).toEqual([true, true]);
});
it('virou o dia com a tela aberta: a semana nova vem sozinha, e quem estava em hoje continua em hoje', async () => {
  visao.vai(sessao.hoje);
  const antes = sessao.agora;
  pediu = [];
  sessao.agora = antes + 7 * 86_400_000;
  flushSync();
  await respira();
  expect(leu(sessao.hoje)).toBe(true);
  visao.acompanha(sessao.hoje);
  expect(visao.dia).toBe(sessao.hoje);
  // Data escolhida fica.
  const longe = somaDias(sessao.hoje, 3);
  visao.vai(longe);
  sessao.agora += 86_400_000;
  visao.acompanha(sessao.hoje);
  expect(visao.dia).toBe(longe);
  sessao.agora = antes;
});
it('ganhar outro acesso, como a dona que passa a atender, também não mexe', async () => {
  const longe = somaDias(sessao.hoje, 21);
  await agenda.mostra(longe);
  vagas.nova = 'v1';
  await rele(['VerAgenda', 'EditarAgenda', 'EditarProntuario']);
  expect(vagas.nova).toBe('v1');
  pediu = [];
  await agenda.recarrega();
  expect(leu(longe)).toBe(true);
});
it('perder e ganhar o acesso às vagas liga e desliga só as vagas', async () => {
  const longe = somaDias(sessao.hoje, 21);
  await agenda.mostra(longe);
  expect(vagas.itens).toHaveLength(1);
  await rele(['VerAgenda']);
  expect(vagas.itens).toEqual([]);
  await rele(['VerAgenda', 'EditarAgenda']);
  expect(vagas.itens).toHaveLength(1);
  pediu = [];
  await agenda.recarrega();
  expect(leu(longe)).toBe(true);
});

describe('a semana que ainda está vindo', () => {
  const c = (id: string, versao = 1): Compromisso => ({ id, paciente: { id: 'p', nome: 'Rui' }, profissional_id: 'marina', sala_id: null, tipo_id: 't', inicio: instante(sessao.hoje, 600, sessao.fuso), fim: instante(sessao.hoje, 630, sessao.fuso), situacao: 'marcado', encaixe: false, nota: null, versao }) as unknown as Compromisso;
  /** O servidor responde quando o teste manda, e com o que ele disser. */
  const segura = (): ((compromissos: Compromisso[]) => Promise<void>)[] => {
    const fila: ((l: Compromisso[]) => Promise<void>)[] = [];
    vi.stubGlobal('fetch', (u: string) => {
      pediu.push(String(u));
      if (!String(u).includes('/agenda?')) return Promise.resolve(new Response(JSON.stringify({ itens: [] })));
      return new Promise((ok) => fila.push((compromissos) => (ok(new Response(JSON.stringify({ ...VAZIA, compromissos, agora: new Date(sessao.agora).toISOString() }))), respira())));
    });
    return fila;
  };
  const longe = (): string => somaDias(sessao.hoje, 70);

  it('abrir o sistema pede a semana de hoje uma vez só', () => expect(aoAbrir).toBe(1));
  it('duas telas que pedem juntas esperam a mesma resposta', async () => {
    const vem = segura();
    const juntas = [agenda.traz(longe()), agenda.mostra(longe())];
    expect(vem).toHaveLength(1);
    await vem[0]!([]);
    await Promise.all(juntas);
    expect(agenda.leu(longe())).toBe(true);
  });
  it('quem pede de dentro de um efeito não pede de novo a cada aviso', async () => {
    const dia = somaDias(longe(), 14), vem = segura();
    let vezes = 0;
    const fim = $effect.root(() => { $effect(() => void (vezes++, agenda.traz(dia))); });
    flushSync();
    agenda.aplica({ ...c('dela'), inicio: instante(dia, 600, sessao.fuso) }, true);
    flushSync();
    expect([vezes, vem.length]).toEqual([1, 1]);
    fim();
    await vem[0]!([]);
  });
  it('a internet voltou no meio: pergunta de novo, porque a resposta que vinha pode ser de antes', async () => {
    const vem = segura();
    void agenda.mostra(somaDias(longe(), 7));
    void agenda.recarrega();
    // A que vinha, a mesma de novo e a de hoje.
    expect(vem).toHaveLength(3);
    for (const f of vem) await f([]);
  });
  it('quem foi marcado enquanto a resposta vinha fica, e quem saiu enquanto isso sai', async () => {
    agenda.aplica(c('velho'));
    const vem = segura();
    void agenda.recarrega();
    // O aviso chega antes da resposta, que foi lida no banco antes dele.
    agenda.aplica(c('novo'), true);
    agenda.aplica(c('mexido', 3), true);
    for (const f of vem) await f([c('mexido', 2)]);
    expect(agenda.doDia(sessao.hoje).map((x) => [x.id, x.versao])).toEqual([['novo', 1], ['mexido', 3]]);
  });
  it('saiu da semana antes de ela chegar, e lá marcaram e desfizeram: a resposta de antes não vale', async () => {
    const dia = somaDias(longe(), 28), vem = segura();
    void agenda.mostra(dia);
    void agenda.mostra(sessao.hoje);
    agenda.aplica({ ...c('desfeito'), inicio: instante(dia, 600, sessao.fuso) }, true);
    // Desfazer tira o horário do banco, e o aviso é só para ler de novo.
    void agenda.recarrega();
    for (let i = 0; i < vem.length; i++) await vem[i]!([]);
    expect(agenda.doDia(dia)).toEqual([]);
  });
});
