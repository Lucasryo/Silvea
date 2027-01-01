import { beforeEach, expect, it, vi } from 'vitest';
import { render } from 'svelte/server';

vi.hoisted(() => {
  const ouve = { addEventListener: () => {} };
  Object.assign(globalThis, ouve, { location: { pathname: '/', search: '' }, document: { ...ouve, hidden: false } });
  Object.defineProperty(navigator, 'onLine', { value: true, configurable: true });
});

import { agenda } from '../agenda/estado.svelte';
import Encerra from './Encerra.svelte';
import type { Ficha, Servicos } from './ficha.svelte';
import OQueFoi from './OQueFoi.svelte';

const tipo = (id: string, nome: string): Servicos['itens'][number] => ({ id, nome, duracao_min: 45, especialidade: null });
const consulta = tipo('consulta', 'Consulta');
const retorno = tipo('retorno', 'Retorno');
const dois = [consulta, retorno];
const marcou = (fechado: boolean, s = consulta): Servicos['marcado'] => ({ ...s, tipo_id: s.id, fechado });
/** A janela de encerrar de Teresa, com o que o servidor já disse que pode ter sido feito. Nulo é que ainda não disse. */
const tela = (servicos: Servicos | null, compromisso_id: string | null = null): string => {
  const dados = { id: 'a1', compromisso_id, paciente: { id: 'teresa', nome: 'Teresa Prado' }, profissional: { id: 'marina' }, ajuda_ia: [], ajuda_ia_contada_em: null, receitas: [], alergias: [], alergia_perguntada: null };
  const nada = (): void => {};
  return render(Encerra, { props: { f: { dados, texto: 'Dor de garganta.', estado: 'salvo', servicos } as unknown as Ficha, nome: 'Teresa Prado', falta: [], nLacunas: 0, tratamentos: [], fecha: nada, onresolve: nada, onparte: nada, onguardou: nada, onpapel: nada, onassinou: nada } }).body;
};
const pinFechado = (t: string): boolean => /<input[^>]*\sdisabled/.test(t);

beforeEach(() => {
  // Quem atende sem ver a agenda não tem nada dela na tela.
  agenda.tipos = [];
  agenda.profissionais = [];
});

it('sem horário marcado, o PIN espera quem atendeu dizer o que fez', () => {
  expect(pinFechado(tela({ itens: dois, marcado: null }))).toBe(true);
});
it('enquanto a lista não chega, o PIN espera e a tela diz por quê', () => {
  const t = tela(null);
  expect(pinFechado(t)).toBe(true);
  expect(t).toContain('Vendo os serviços desta consulta.');
});
it('com horário, com um serviço só ou sem nenhum, não há o que escolher', () => {
  expect(pinFechado(tela(null, 'c1'))).toBe(false);
  expect(pinFechado(tela({ itens: [consulta], marcado: null }))).toBe(false);
  expect(pinFechado(tela({ itens: [], marcado: null }))).toBe(false);
});
it('o que a recepção marcou no meio da consulta vale até quem atendeu trocar', () => {
  expect(pinFechado(tela({ itens: dois, marcado: marcou(false) }))).toBe(false);
  const t = tela({ itens: dois, marcado: marcou(true) });
  expect(pinFechado(t)).toBe(false);
  expect(t).toContain('A recepção já fechou este horário como Consulta.');
});
const lista = (tipo: string, servicos = dois, marcado: Servicos['marcado'] = null): string => render(OQueFoi, { props: { paciente: 'teresa', prof: 'marina', servicos, marcado, tipo, onescolhe: () => {} } }).body;
it('nenhum serviço vem escolhido, e a frase pede a escolha até ela ser feita', () => {
  expect(lista('')).toContain('Escolha o que foi feito.');
  expect(lista('')).toContain('Retorno');
  expect(lista('')).not.toContain('aria-pressed="true"');
  expect(lista('retorno')).toContain('aria-pressed="true"');
  expect(lista('retorno')).not.toContain('Escolha o que foi feito.');
});
it('o serviço da recepção aparece com nome, mesmo fora do que a pessoa faz', () => {
  const t = lista('consulta', [retorno], marcou(false));
  expect(t).toContain('A recepção marcou Consulta durante a consulta.');
  expect(t.match(/aria-pressed="true"/g)).toHaveLength(1);
  expect(t).toContain('Retorno');
});
