// @vitest-environment happy-dom
import { flushSync } from 'svelte';
import { expect, it } from 'vitest';
import { avisos } from '../nucleo/avisos.svelte';
import { rota } from '../nucleo/rota.svelte';
import { deixa, larga, leDeixada, voltaAoCadastro } from './deixada.svelte';

it('aumentar o plano no meio de um cadastro guarda o que foi escrito e oferece a volta', async () => {
  rota.vai('/comecar/equipe');
  deixa({ nome: 'Bia Moura', email: 'bia@lumiar.exemplo', cargo: 'Recepcao', volta: '/comecar/equipe' }, '/meu-plano?mais=1');
  flushSync();
  expect(rota.pedacos[0]).toBe('meu-plano');
  expect(avisos.atual).toBeNull();
  rota.vai('/hoje');
  flushSync();
  await Promise.resolve();
  expect(avisos.atual?.texto).toBe('O cadastro de Bia está guardado.');
  expect(leDeixada()).toMatchObject({ nome: 'Bia Moura', cargo: 'Recepcao' });
  larga();
  expect(leDeixada()).toBeNull();
});

it('plano aumentado: volta direto ao cadastro, sem recado a mais, e sem nada guardado fica onde está', async () => {
  avisos.atual = null;
  deixa({ nome: 'Bia Moura', email: 'bia@lumiar.exemplo', cargo: 'Recepcao', volta: '/equipe' }, '/meu-plano?mais=1');
  flushSync();
  voltaAoCadastro();
  flushSync();
  await Promise.resolve();
  expect([rota.pedacos[0], rota.parametros.has('nova')]).toEqual(['equipe', true]);
  expect(avisos.atual).toBeNull();
  larga();
  rota.vai('/meu-plano');
  voltaAoCadastro();
  expect(rota.pedacos[0]).toBe('meu-plano');
});
