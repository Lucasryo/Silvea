import { beforeEach, expect, it, vi } from 'vitest';
import { render } from 'svelte/server';

vi.hoisted(() => {
  const ouve = { addEventListener: () => {} };
  Object.assign(globalThis, ouve, { location: { pathname: '/', search: '' }, document: { ...ouve, hidden: false } });
});

import { agenda } from '../agenda/estado.svelte';
import type { Profissional } from '../nucleo/tipos';
import Encerra from './Encerra.svelte';
import type { Ficha } from './ficha.svelte';
import OQueFoi from './OQueFoi.svelte';

const tipos = [{ id: 'consulta', nome: 'Consulta', duracao_min: 45 }, { id: 'retorno', nome: 'Retorno', duracao_min: 30 }];
/** A janela de encerrar de Teresa, com a Marina, que faz os dois, ou com o Davi, que só faz a consulta. */
const tela = (com: string, compromisso_id: string | null): string => {
  const dados = { id: 'a1', compromisso_id, paciente: { id: 'teresa', nome: 'Teresa Prado' }, profissional: { id: com }, ajuda_ia: [], ajuda_ia_contada_em: null };
  const nada = (): void => {};
  return render(Encerra, { props: { f: { dados, texto: 'Dor de garganta.', estado: 'salvo' } as unknown as Ficha, nome: 'Teresa Prado', falta: [], nLacunas: 0, tratamentos: [], fecha: nada, onresolve: nada, onparte: nada, onguardou: nada } }).body;
};
const pinFechado = (t: string): boolean => /<input[^>]*\sdisabled/.test(t);

beforeEach(() => {
  agenda.tipos = tipos as unknown as typeof agenda.tipos;
  agenda.profissionais = [{ id: 'marina', nome: 'Marina', curto: 'Marina', tipos }, { id: 'davi', nome: 'Davi', curto: 'Davi', tipos: tipos.slice(0, 1) }] as unknown as Profissional[];
});

it('sem horário marcado, o PIN espera quem atendeu dizer o que fez', () => {
  expect(pinFechado(tela('marina', null))).toBe(true);
});
it('com horário, ou com um serviço só, não há o que escolher', () => {
  expect(pinFechado(tela('marina', 'c1'))).toBe(false);
  expect(pinFechado(tela('davi', null))).toBe(false);
});
it('nenhum serviço vem escolhido, e a frase pede a escolha até ela ser feita', () => {
  const lista = (tipo: string): string => render(OQueFoi, { props: { paciente: 'teresa', prof: 'marina', tipo, onescolhe: () => {} } }).body;
  expect(lista('')).toContain('Escolha o que foi feito.');
  expect(lista('')).toContain('Retorno');
  expect(lista('')).not.toContain('aria-pressed="true"');
  expect(lista('retorno')).toContain('aria-pressed="true"');
  expect(lista('retorno')).not.toContain('Escolha o que foi feito.');
});
