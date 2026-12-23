import { casa, ordemDe } from '../areas.svelte';
import type { AreaId } from '../tipos';

const SEM: AreaId[] = ['nutricao', 'psicologia', 'fono', 'veterinaria'];
/** Quem atende manda: a nutricionista de uma clínica médica também não procura onde dói. */
export async function semCorpo(): Promise<boolean> {
  const a = await casa.busca();
  return SEM.includes(a.minha ?? ordemDe(a)[0] ?? 'medica');
}
