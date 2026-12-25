import { le, pede } from '../nucleo/api';
import { uuid7 } from '../nucleo/id';
import type { ReceitaPedida } from '../nucleo/pedidos.svelte';
import { semAcento } from '../nucleo/texto';
import type { ItemReceita, Medicamento, Receita } from '../nucleo/tipos';
import { doTexto, itemDe } from './leitura';

/** A frase da evolução vira item. Só casa com o catálogo se o nome começar igual; senão fica como foi escrita. */
async function itemDaFrase(frase: string): Promise<ItemReceita | null> {
  const t = doTexto(frase);
  if (!t) return null;
  const b = semAcento(t.nome);
  const { itens } = await le<{ itens: Medicamento[] }>(`/medicamentos?busca=${encodeURIComponent(t.nome.split(' ')[0]!)}`).catch(() => ({ itens: [] }));
  const igual = itens.filter((m) => semAcento(m.nome).startsWith(b));
  // Dois tamanhos do mesmo remédio e a frase não disse qual: não escolhe pela pessoa.
  const m = igual.length === 1 ? igual[0] : itens.find((x) => semAcento(x.nome) === b);
  return itemDe(m ?? { id: null, nome: t.nome, unidade: 'comprimido', tipo: 'simples' }, t.como);
}
/** O rascunho da receita, já com o que foi escrito. Serve à tela Receitas e à receita dentro da consulta. */
export async function criaReceita(p: ReceitaPedida): Promise<Receita> {
  const itens = [...(p.itens ?? []), ...(await Promise.all(p.frases.map(itemDaFrase))).filter((x) => x !== null)];
  return pede<Receita>('POST', '/receitas', { id: uuid7(), paciente_id: p.paciente.id, atendimento_id: p.atendimento_id, itens }, { repete: true });
}
