import { avisos } from '../nucleo/avisos.svelte';
import { buscaDe, noCatalogo } from '../faz/remedio';
import { le, pede } from '../nucleo/api';
import { uuid7 } from '../nucleo/id';
import type { ReceitaPedida } from '../nucleo/pedidos.svelte';
import type { ItemReceita, Medicamento, Receita } from '../nucleo/tipos';
import type { Leitura } from './corta';
import { mesmoNome, type Ficou } from './ficou';
import { itemDe } from './frase';
import { alta } from '../nucleo/tempo';

/** O remédio dito vira item. Só casa com o catálogo quando é um só; senão fica como foi escrito, e o tipo quem diz é a pessoa. */
export async function itemDito(x: { nome: string; como: string; trecho: string }): Promise<ItemReceita> {
  const { itens } = await le<{ itens: Medicamento[] }>(`/medicamentos?busca=${encodeURIComponent(buscaDe(x.nome))}`).catch(() => ({ itens: [] }));
  // A força é de quem receita: sem número no texto, o papel não ganha um.
  const v = noCatalogo(x.nome, x.como, itens).filter((m) => /\d/.test(x.nome) || !/\d/.test(m.nome));
  return itemDe(v.length === 1 ? v[0]! : { id: null, nome: alta(x.nome), unidade: '' }, x.como, x.trecho);
}
/**
 * O que entra na receita num toque: a leitura escolhida, ou a linha como foi escrita. Cada item fica preso ao pedaço inteiro
 * da pergunta, e é assim que a resposta vale nas outras telas.
 */
export const itensDe = (x: Ficou, l?: Leitura): Promise<ItemReceita[]> =>
  Promise.all((l?.itens ?? [{ nome: x.nome || x.trecho, como: x.como }]).map((i) => itemDito({ nome: alta(i.nome), como: i.como, trecho: x.frase ?? x.trecho })));
/** O rascunho da receita, já com o que foi escrito. O que precisa de resposta não entra: a receita abre com a pergunta em cima. */
export async function criaReceita(p: ReceitaPedida): Promise<{ receita: Receita }> {
  let ditos: { nome: string; como: string; trecho: string }[] = [];
  if (p.texto?.trim()) {
    const l = await import('../atendimento/le');
    await l.prontos();
    ditos = l.leRemedios(p.texto).itens.filter((x) => !p.ja?.some((n) => mesmoNome(n, x.nome)));
  }
  const itens = [...(p.itens ?? []), ...(await Promise.all(ditos.map(itemDito)))];
  const receita = await pede<Receita>('POST', '/receitas', { id: uuid7(), paciente_id: p.paciente.id, atendimento_id: p.atendimento_id, itens }, { repete: true });
  avisos.naTela();
  return { receita };
}
