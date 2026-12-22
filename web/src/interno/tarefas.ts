import type { Tarefa } from '../gestao/tipos';
import { pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { sessao } from '../nucleo/sessao.svelte';
import { diaFalado, horaDe, partes } from '../nucleo/tempo';
import type { Cargo, Id } from '../nucleo/tipos';
import { anotado } from './anota';

export const CARGOS: { v: Cargo; t: string }[] = [
  { v: 'Recepcao', t: 'Recepção' },
  { v: 'Profissional', t: 'Quem atende' },
  { v: 'Enfermagem', t: 'Enfermagem' },
  { v: 'Financeiro', t: 'Financeiro' },
  { v: 'Gerencia', t: 'Gerência' },
];
/** "hoje, 15:00" ou "amanhã, 08:00". */
export const quandoVence = (prazo: string): string => `${diaFalado(partes(prazo, sessao.fuso).dia, sessao.hoje).toLowerCase()}, ${horaDe(prazo, sessao.fuso)}`;
export const lida = (texto: string): ReturnType<typeof anotado> => anotado(texto, sessao.hoje, sessao.minuto, sessao.fuso);

export interface NovaTarefa { texto: string; prazo?: string | null; para?: Id | undefined; para_cargo?: Cargo | undefined; paciente_id?: Id | undefined; recado_id?: Id | undefined }
export const cria = (n: NovaTarefa): Promise<Tarefa> => pede<Tarefa>('POST', '/tarefas', { id: uuid7(), ...n }, { repete: true });
export const marca = (t: Pick<Tarefa, 'id' | 'versao'>, feita: boolean): Promise<Tarefa> => pede<Tarefa>('POST', `/tarefas/${t.id}/feita`, { versao: t.versao, feita });

/** Marca como feita e oferece voltar. Devolve se deu certo. */
export async function conclui(t: Tarefa, depois: () => void): Promise<boolean> {
  try {
    const n = await marca(t, true);
    depois();
    avisos.mostra(`Feito: ${t.texto}`, () => void marca(n, false).then(depois, (e: unknown) => avisos.ruim(recado(e))));
    return true;
  } catch (e) {
    avisos.ruim(recado(e));
    return false;
  }
}
