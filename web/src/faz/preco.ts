import { agenda } from '../agenda/estado.svelte';
import { quanto } from '../agenda/quanto.svelte';
import { quemSao } from '../agenda/quem.svelte';
import { dizPreco, dizTudo, type Precos } from '../agenda/servico';
import { sessao } from '../nucleo/sessao.svelte';
import { alta } from '../nucleo/tempo';
import type { Id } from '../nucleo/tipos';

/** O preço no cartão de marcar, para quem paga pela ficha: o convênio dela, ou particular. Desce à parte: só marcar precisa. */
const tabela = (quem?: Id): Precos | null => {
  const f = quemSao.de(quem)?.convenio;
  // Convênio só escrito na ficha não tem preço para dizer.
  return f && !f.id ? null : quanto.de(f?.id ?? null, sessao.hoje);
};
export async function busca(quem?: Id): Promise<void> {
  const f = quem && (await quemSao.busca(quem))?.convenio;
  if (!f || f.id) await quanto.busca(f ? f.id : null, sessao.hoje);
}
export const doServico = (tipo: Id, prof: Id | '', quem?: Id): string => dizTudo({ tipo, prof, dur: agenda.duracaoDe(prof, tipo) }, tabela(quem));
export function daConta(tipo: Id | null, prof: Id | null, quem?: Id): string {
  const p = tabela(quem), v = tipo && prof && dizPreco(p, tipo, prof);
  return v ? `${alta(v)}, ${p?.convenio ?? 'particular'}. ` : '';
}
