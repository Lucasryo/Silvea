import { tudo } from '../dinheiro/fonte.svelte';
import type { Regra } from '../dinheiro/tipos';
import { le } from '../nucleo/api';
import { sessao } from '../nucleo/sessao.svelte';
import type { AgendaResposta } from '../nucleo/tipos';

/** Uma pessoa só atende e ninguém criou regra: não existe repasse, tudo o que entrou já é da clínica. */
export const atendeSo = (quemAtende: number, regras: number): boolean => quemAtende === 1 && !regras;
/** A mesma pergunta, para quem não tem as regras em mãos. Na dúvida, responde que há repasse. */
export async function semRepasse(): Promise<boolean> {
  if (!sessao.tem('repasses') || !sessao.pode('VerAgenda')) return false;
  try {
    const regras = (await tudo<Regra>('/repasses/regras')).itens.length;
    if (regras) return false;
    return atendeSo((await le<AgendaResposta>(`/agenda?de=${sessao.hoje}&ate=${sessao.hoje}`)).profissionais.length, regras);
  } catch {
    return false;
  }
}
