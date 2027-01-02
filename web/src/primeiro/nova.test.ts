// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest';
import { sessao } from '../nucleo/sessao.svelte';
import type { Eu } from '../nucleo/tipos';
import { comeco } from './chegada.svelte';
import { CHAVE, clinicaNova } from './nova';

/** Quem diz se a clínica começou é o servidor, pelo que aconteceu nela. Aparelho novo e horário longe não mudam nada. */
let pediu: string[];
let diz: unknown;
const dentro = (clinica: string, permissoes = ['VerAgenda']): void => {
  sessao.eu = { permissoes, modulos: [], usuario: { id: 'u' }, clinica: { id: clinica, nome: 'Clínica' } } as unknown as Eu;
  sessao.clinica = sessao.eu.clinica;
};
beforeEach(() => {
  pediu = [];
  localStorage.clear();
  vi.stubGlobal('fetch', async (c: string) => {
    pediu.push(c.replace('/api/v1', ''));
    return new Response(JSON.stringify(c.includes('/agenda') ? { compromissos: [], bloqueios: [], agora: '2027-01-02T12:00:00Z' } : diz), { headers: { 'content-type': 'application/json' } });
  });
});

it('quem já atendeu não vê o primeiro dia de novo, em aparelho novo e sem horário nas últimas semanas', async () => {
  dentro('antiga');
  diz = { recebe: 'particular', acabou: true, comecou: true };
  expect(await clinicaNova()).toBe(false);
  expect([comeco.v, comeco.recebe, comeco.comecou]).toEqual([null, 'particular', true]);
  expect(pediu).toEqual(['/primeiros-passos']);
  await clinicaNova();
  expect(pediu, 'dito que começou, não se pergunta mais').toHaveLength(1);
});
it('a clínica vazia é nova mesmo depois dos primeiros dias, e o que o aparelho guardou não manda', async () => {
  dentro('vazia');
  localStorage.setItem(CHAVE, 'vazia');
  diz = { recebe: null, acabou: true, comecou: false };
  expect(await clinicaNova()).toBe(true);
  diz = { recebe: null, acabou: true, comecou: true };
  expect(await clinicaNova(), 'marcou em outro aparelho').toBe(false);
});
it('sem resposta a tela fica como está, e quem não vê a agenda nem pergunta', async () => {
  dentro('muda');
  vi.stubGlobal('fetch', async () => { throw new TypeError('sem rede'); });
  expect(await clinicaNova()).toBe(false);
  dentro('outra', []);
  expect(await clinicaNova()).toBe(false);
});
