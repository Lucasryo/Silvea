import { SvelteMap } from 'svelte/reactivity';
import { le } from '../../nucleo/api';
import type { Id } from '../../nucleo/tipos';
import { especie } from '../dados';
import type { Especie, TutorCurto } from '../tipos';

/** De quem é cada animal da lista. A resposta da busca traz só o nome do bicho, e três se chamam Thor. */
export const donos = new SvelteMap<Id, { tutor: string; especie: string }>();
const pedidos = new Set<Id>();
export async function traz(ids: Id[]): Promise<void> {
  const novos = ids.filter((x) => !pedidos.has(x));
  novos.forEach((x) => pedidos.add(x));
  for (let i = 0; i < novos.length; i += 60) {
    const lote = novos.slice(i, i + 60);
    try {
      const r = await le<{ itens: { paciente_id: Id; especie: Especie; tutor: TutorCurto }[] }>(`/animais?ids=${lote.join(',')}`);
      for (const a of r.itens) donos.set(a.paciente_id, { tutor: a.tutor.nome, especie: especie(a.especie).toLowerCase() });
    } catch {
      // Sem a resposta a lista segue com nome e telefone, e tenta de novo na próxima vez.
      lote.forEach((x) => pedidos.delete(x));
    }
  }
}
/** Trocou de tutor ou mudou a ficha: na próxima lista, pergunta de novo. */
export const esquece = (): void => pedidos.clear();
