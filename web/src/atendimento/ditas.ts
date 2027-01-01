import { SvelteSet } from 'svelte/reactivity';
import { le } from '../nucleo/api';
import { semAcento } from '../nucleo/texto';
import type { Id } from '../nucleo/tipos';

/** "A mãe tem alergia a penicilina": a pessoa disse que a alergia escrita não é de quem está sendo atendido. Aqui a tela se cala na hora; quem guarda é o servidor, e vale enquanto a frase for a mesma. */
const deOutro = new SvelteSet<string>();
const chave = (paciente: Id, s: string): string => `${paciente} ${semAcento(s).trim()}`;
export const naoEhDele = (paciente: Id, s: string): void => void deOutro.add(chave(paciente, s));
/** O texto mudou e agora pode ser dele: volta a perguntar. */
export const podeSerDele = (paciente: Id, s: string): void => void deOutro.delete(chave(paciente, s));
export const doOutro = (paciente: Id, s: string): boolean => deOutro.has(chave(paciente, s));

const lembradas = new Set<Id>();
/** As respostas guardadas nesta consulta, uma vez por tela aberta. Sem rede, a pergunta fica, e tenta na próxima. */
export async function lembra(paciente: Id, consulta: Id): Promise<void> {
  if (lembradas.has(consulta)) return;
  lembradas.add(consulta);
  try {
    for (const s of (await le<{ respondidas?: string[] }>(`/atendimentos/${consulta}/relido`, { tentativas: 1 })).respondidas ?? []) naoEhDele(paciente, s);
  } catch {
    lembradas.delete(consulta);
  }
}
