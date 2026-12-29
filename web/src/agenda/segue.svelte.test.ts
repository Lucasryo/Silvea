// @vitest-environment happy-dom
import { flushSync } from 'svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import { segunda, somaDias } from '../nucleo/tempo';
import type { Eu } from '../nucleo/tipos';
import { agenda } from './estado.svelte';
import { segueAgenda } from './segue.svelte';
import { vagas } from './vagas.svelte';

const eu = (permissoes: string[]): Eu => ({ usuario: { id: 'bia', profissional_id: null }, permissoes, modulos: [], areas: ['medica'], area: 'medica' }) as unknown as Eu;
const VAZIA = { agora: new Date().toISOString(), profissionais: [], salas: [], tipos: [], compromissos: [], bloqueios: [] };
let pediu: string[];
let solta: () => void;
const respira = (): Promise<void> => new Promise((ok) => setTimeout(ok, 5));
const rele = async (permissoes: string[]): Promise<void> => {
  sessao.eu = eu(permissoes);
  flushSync();
  await respira();
};
const semana = (dia: string): string => `/agenda?de=${segunda(dia)}`;
const leu = (dia: string): boolean => pediu.some((u) => u.includes(semana(dia)));

beforeEach(async () => {
  pediu = [];
  vi.stubGlobal('fetch', async (u: string) => {
    pediu.push(String(u));
    return new Response(JSON.stringify(String(u).includes('/agenda?') ? VAZIA : { itens: [{ id: 'v1' }] }), { status: 200 });
  });
  sessao.eu = eu(['VerAgenda', 'EditarAgenda']);
  solta = $effect.root(() => segueAgenda());
  flushSync();
  await respira();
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
