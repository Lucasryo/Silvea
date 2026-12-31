// @vitest-environment happy-dom
import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Ficha as Consulta } from '../../atendimento/ficha.svelte';
import { passos } from '../../desfazer/passos.svelte';
import { pal } from '../palavras.svelte';
import { SISTEMAS } from '../sistemas';
import AoLado from './AoLado.svelte';
import { Vivo } from './vivo.svelte';

/** Mexer na escala do corpo do animal relê só o que o escore muda: a frase da parte Exame e as linhas no tempo. */
const corpo = vi.hoisted(() => ({ pronto: false, escore: (_: number): void => {}, mostra: (): number | null => null }));
vi.mock('../animal/corpo/Bicho3D.svelte', () => ({
  default: (_: unknown, p: { escore: number | null; onescore: (n: number) => void }) => {
    corpo.escore = (n) => p.onescore(n);
    corpo.mostra = () => p.escore;
    corpo.pronto = true;
    return {};
  },
}));
vi.mock('../animal/Cartao.svelte', () => ({ default: () => {} }));

// As partes descem só na hora: com a máquina cheia, isso passa dos cinco segundos de sempre.
vi.setConfig({ testTimeout: 30_000 });
let foram: string[];
let versao: number;
let escore: number | null;
let solta: () => void;
let janela: Record<string, unknown> | undefined;
const ficha = { id: 'sinais_animal', area: 'veterinaria', nome: 'Exame', texto: '', partes: [{ nome: '', campos: [{ id: 'escore', nome: 'Escore corporal', curto: 'Escore', tipo: 'numero', unidade: null, casas: 0, opcoes: [] }] }], contas: [], linhas: ['escore'] };
const avaliacao = (): object => ({ id: 'v1', ficha: 'sinais_animal', quando: '2026-12-21T13:20:00Z', por: 'Dra. Yara Monte', valores: { escore }, contas: {}, faltou: {}, nota: null, atendimento_id: 'a1', versao });
function responde(metodo: string, u: string, corpo: string | undefined): object {
  if (metodo !== 'GET') {
    const e = JSON.parse(corpo!) as { versao?: number; valores: { escore: number } };
    if (metodo === 'PATCH') expect(e.versao).toBe(versao);
    versao++;
    escore = e.valores.escore;
    return avaliacao();
  }
  if (u === '/fichas') return { itens: [ficha] };
  if (u === '/areas') return { itens: [], minha: 'veterinaria', mais: [], ordem: ['veterinaria'] };
  if (u.endsWith('/animal')) return { especie: 'cao', porte: 'medio' };
  if (u.includes('/avaliacoes/linhas')) return { linhas: escore === null ? [] : [{ id: 'escore', nome: 'Escore', unidade: null, pontos: [{ em: '2026-12-21T13:20:00Z', v: escore }] }] };
  if (u.includes('/avaliacoes')) return { itens: escore === null ? [] : [avaliacao()] };
  return { itens: [], boxes: [], estudos: [], pedidos: [], contas: [], fora: {} };
}
beforeEach(() => {
  foram = [];
  versao = 0;
  escore = null;
  corpo.pronto = false;
  pal.bicho = true;
  solta = passos.liga();
  vi.stubGlobal('fetch', async (u: string, o: RequestInit) => {
    const c = u.replace('/api/v1', '');
    foram.push(`${o.method} ${c}`);
    // Toda escrita volta com o passo que ela criou, e as contas do paciente se releem por ele.
    const passo = { id: 's1', titulo: 'Fazer avaliação', pode: true };
    return new Response(JSON.stringify(responde(o.method!, c, o.body as string | undefined)), { headers: o.method === 'GET' ? {} : { 'x-passo': encodeURIComponent(JSON.stringify(passo)) } });
  });
});
afterEach(async () => {
  if (janela) await unmount(janela);
  janela = undefined;
  pal.bicho = false;
  solta();
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
});

it('cada ajuste grava uma vez e relê só a ficha de exame e as contas, e o que veio de fora ainda chega', async () => {
  const vivo = new Vivo('p1', 'a1', SISTEMAS.veterinaria.partes);
  const f = { dados: { id: 'a1', paciente: { id: 'p1' } }, marcas: [], minha: true, marca: () => {} } as unknown as Consulta;
  let vez = $state(0);
  janela = mount(AoLado, { target: document.body, props: { f, vivo, onboca: () => {}, nome: 'Bidu', get vez() { return vez; } } });
  const exame = vivo.partes.find((p) => p.id === 'exame')!;
  /** Espera a tela sossegar: um pedido a mais, que saia depois, também conta. */
  const parado = async (): Promise<string[]> => {
    for (let n = -1; n !== foram.length; flushSync()) {
      n = foram.length;
      await new Promise((r) => setTimeout(r, 300));
    }
    return foram.splice(0).toSorted();
  };
  await vi.waitUntil(() => corpo.pronto, { timeout: 10_000 });
  vivo.tudo();
  await vi.waitUntil(() => vivo.av && vivo.contas?.lista, { timeout: 10_000 });
  await parado();
  expect(vivo.diz(exame)).toBe('Nada medido ainda');

  const contas = 'GET /pacientes/p1/calculos';
  const relidas = ['GET /pacientes/p1/avaliacoes', 'GET /pacientes/p1/avaliacoes/linhas?ficha=sinais_animal'];
  corpo.escore(6);
  expect(await parado()).toEqual([...relidas, contas, 'POST /pacientes/p1/avaliacoes']);
  expect(vivo.diz(exame)).toContain('Escore 6');

  // Dois ajustes seguidos: o segundo leva a versão que o primeiro deixou.
  corpo.escore(7);
  corpo.escore(8);
  expect(await parado()).toEqual([...relidas, ...relidas, contas, 'PATCH /avaliacoes/v1', 'PATCH /avaliacoes/v1'].toSorted());
  expect(corpo.mostra()).toBe(8);
  expect(vivo.diz(exame)).toContain('Escore 8');

  // A ficha de exame guardada em outra parte da consulta: o corpo lê de novo.
  versao++;
  escore = 4;
  vez++;
  await parado();
  expect(corpo.mostra()).toBe(4);
});
