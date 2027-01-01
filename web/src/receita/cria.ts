import { avisos } from '../nucleo/avisos.svelte';
import { buscaDe, noCatalogo } from '../faz/remedio';
import { le, pede } from '../nucleo/api';
import { uuid7 } from '../nucleo/id';
import type { ReceitaPedida } from '../nucleo/pedidos.svelte';
import type { ItemReceita, Medicamento, Receita } from '../nucleo/tipos';
import { mesmoNome } from './ficou';
import { itemDe } from './leitura';
import { unidadeDita } from './unidade';

/** O remédio dito vira item. Só casa com o catálogo quando é um só; senão fica como foi escrito, e o tipo quem diz é a pessoa. */
export async function itemDito(x: { nome: string; como: string }): Promise<ItemReceita> {
  const { itens } = await le<{ itens: Medicamento[] }>(`/medicamentos?busca=${encodeURIComponent(buscaDe(x.nome))}`).catch(() => ({ itens: [] }));
  const v = noCatalogo(x.nome, x.como, itens);
  return itemDe(v.length === 1 ? v[0]! : { id: null, nome: x.nome, unidade: unidadeDita(x.como, x.nome) }, x.como);
}
/**
 * O rascunho da receita, já com o que foi escrito. Serve à tela Receitas e à receita dentro da consulta. `duvida` são os
 * remédios ditos sem ficar claro se entram: a tela pergunta, e nenhum some calado.
 */
export async function criaReceita(p: ReceitaPedida): Promise<{ receita: Receita; duvida: string[] }> {
  let ditos: { nome: string; como: string }[] = [], duvida: string[] = [];
  if (p.texto?.trim()) {
    const l = await import('../atendimento/le');
    await l.prontos();
    ({ itens: ditos, duvida } = l.leRemedios(p.texto));
    ditos = ditos.filter((x) => !p.ja?.some((n) => mesmoNome(n, x.nome)));
  }
  const itens = [...(p.itens ?? []), ...(await Promise.all(ditos.map(itemDito)))];
  const receita = await pede<Receita>('POST', '/receitas', { id: uuid7(), paciente_id: p.paciente.id, atendimento_id: p.atendimento_id, itens }, { repete: true });
  avisos.naTela();
  return { receita, duvida };
}
