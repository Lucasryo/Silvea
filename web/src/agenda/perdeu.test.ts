import { expect, it, vi } from 'vitest';

vi.hoisted(() => {
  const ouve = { addEventListener: () => {} };
  Object.assign(globalThis, ouve, { location: { pathname: '/', search: '' }, document: { ...ouve, hidden: false } });
});

import { avisos } from '../nucleo/avisos.svelte';
import type { Compromisso } from '../nucleo/tipos';
import { agenda } from './estado.svelte';

const antes = { id: 'c1', paciente: { id: 'p1', nome: 'Teresa Prado' }, profissional_id: 'marina', sala_id: null, tipo_id: 't', inicio: '2027-01-04T18:30:00Z', fim: '2027-01-04T19:15:00Z', situacao: 'marcado', encaixe: false, versao: 3 } as unknown as Compromisso;
const depois = { ...antes, inicio: '2027-01-05T18:30:00Z', fim: '2027-01-05T19:15:00Z', versao: 4 };
const resposta = (status: number, corpo: unknown): Response => new Response(JSON.stringify(corpo), { status, headers: { 'content-type': 'application/json' } });

it('remarcou e a resposta se perdeu: a tela confere e diz que valeu, em vez de dizer que a internet caiu', async () => {
  const ruim = vi.spyOn(avisos, 'ruim'), diz = vi.spyOn(avisos, 'mostra');
  const pedidos: string[] = [];
  vi.stubGlobal('fetch', async (_: string, i: RequestInit) => {
    pedidos.push(i.method ?? 'GET');
    if (i.method !== 'PATCH') return resposta(200, depois);
    // Da primeira vez gravou e a resposta não chegou. Da segunda, a versão já andou.
    if (pedidos.length === 1) throw new TypeError('caiu');
    return resposta(409, { erro: { codigo: 'versao_antiga', mensagem: 'Outra pessoa mudou isto agora.' } });
  });
  agenda.comps.set('c1', antes);
  expect(await agenda.move('c1', { inicio: depois.inicio, profissional_id: 'marina', sala_id: null })).toBe(true);
  expect(pedidos.slice(0, 3)).toEqual(['PATCH', 'PATCH', 'GET']);
  expect(ruim).not.toHaveBeenCalled();
  expect(diz.mock.calls[0]?.[0]).toContain('Teresa Prado foi para');
  expect(agenda.comps.get('c1')?.inicio).toBe(depois.inicio);
});
