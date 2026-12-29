import { beforeEach, expect, test } from 'vitest';
import { avisos } from '../nucleo/avisos.svelte';
import type { Tipo } from '../salas/catalogo';
import type { Catalogo } from '../salas/catalogo.svelte';
import { SO_O_VALOR } from '../salas/guarda';
import { Escritos } from './escritos.svelte';

let lista: Tipo[];
/** Cada gravação espera a sua vez de responder, como no servidor. */
let espera: ((foi: boolean) => void)[];
const tipo = (id: string, preco: number | null): Tipo => ({ id, nome: id, preco, ativo: true, duracao_min: 30 }) as Tipo;
const c = {
  em: () => lista.filter((t) => t.ativo),
  // Como o catálogo de verdade: põe na tela, grava, e volta atrás quando não deu.
  async muda(_: 'tipos', x: Tipo, m: Partial<Tipo>, diz: string, volta?: () => void) {
    lista = lista.map((t) => (t.id === x.id ? { ...x, ...m } : t));
    const foi = await new Promise<boolean>((r) => espera.push(r));
    if (foi) avisos.mostra(diz, volta);
    else lista = lista.map((t) => (t.id === x.id ? x : t));
    return foi;
  },
} as unknown as Catalogo;
const respira = (): Promise<void> => new Promise((r) => setTimeout(r));
async function responde(foi: boolean): Promise<void> {
  await respira();
  espera.shift()!(foi);
  await respira();
}

beforeEach(() => {
  lista = [tipo('consulta', 40000), tipo('retorno', null)];
  espera = [];
  avisos.atual = null;
});

test('a gravação falhou e a pessoa voltou ao preço de antes: o passo segue', async () => {
  const e = new Escritos(c);
  e.campo.consulta = '500';
  const foi = e.poe('consulta');
  await responde(false);
  expect(await foi).toBe(false);
  expect(e.campo.consulta).toBe('500');
  e.campo.consulta = '400';
  expect(await e.poe('consulta')).toBe(true);
  expect(await e.poe('consulta')).toBe(true);
  expect(espera).toHaveLength(0);
});

test('atendimento novo escrito e não incluído conta: o botão não diz Seguir sem preço', () => {
  lista = [tipo('retorno', null)];
  const e = new Escritos(c);
  expect(e.temPreco()).toBe(false);
  e.novo.nome = 'Avaliação';
  expect(e.temPreco()).toBe(true);
  e.novo = { nome: ' ', preco: '200' };
  expect(e.temPreco()).toBe(true);
});

test('o primeiro preço grava calado, e o recado de outra linha não some com ele', async () => {
  const e = new Escritos(c);
  e.campo.retorno = '100';
  const um = e.poe('retorno');
  await respira();
  const dois = e.tira('consulta');
  await respira();
  expect(espera).toHaveLength(1);
  await responde(true);
  await um;
  expect(avisos.atual).toBeNull();
  await responde(true);
  await dois;
  expect(avisos.atual).toMatchObject({ texto: 'consulta saiu da lista.' });
});

test('valor que não se lê fica no campo, com o erro, e nada é gravado', async () => {
  const e = new Escritos(c);
  e.campo.consulta = 'muito';
  expect(await e.poe('consulta')).toBe(false);
  expect(e.ruins.consulta).toBe(SO_O_VALOR);
  expect(espera).toHaveLength(0);
});
