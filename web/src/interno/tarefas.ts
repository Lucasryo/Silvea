import type { Passagem, Tarefa } from '../gestao/tipos';
import { pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { sessao } from '../nucleo/sessao.svelte';
import { diaCurto, diaDaSemana, horaDe, partes, SEMANA, somaDias } from '../nucleo/tempo';
import type { Cargo, Id } from '../nucleo/tipos';
import { anotado } from './anota';

export { CARGOS } from '../modulos/regra';
/** "hoje, 15:00" ou "terça, 05/01, 08:00": a data vai junto do nome do dia, para conferir sem fazer conta. */
export const quandoVence = (prazo: string): string => {
  const { dia } = partes(prazo, sessao.fuso);
  const nome = dia === sessao.hoje ? 'hoje' : `${dia === somaDias(sessao.hoje, 1) ? 'amanhã, ' : ''}${SEMANA[diaDaSemana(dia)]}, ${diaCurto(dia)}`;
  return `${nome}, ${horaDe(prazo, sessao.fuso)}`;
};
export const lida = (texto: string): ReturnType<typeof anotado> => anotado(texto, sessao.hoje, sessao.minuto, sessao.fuso);

export interface NovaTarefa { texto: string; prazo?: string | null; para?: Id | undefined; para_cargo?: Cargo | undefined; paciente_id?: Id | undefined; recado_id?: Id | undefined }
export const cria = (n: NovaTarefa): Promise<Tarefa> => pede<Tarefa>('POST', '/tarefas', { id: uuid7(), ...n }, { repete: true });
export const marca = (t: Pick<Tarefa, 'id' | 'versao'>, feita: boolean): Promise<Tarefa> => pede<Tarefa>('POST', `/tarefas/${t.id}/feita`, { versao: t.versao, feita });

/** Quem recebeu o último pedido meu. Quem pede costuma pedir à mesma pessoa, e o botão diz o nome antes de mandar. */
export function deSempre(v: Pick<Tarefa, 'de' | 'para' | 'para_cargo' | 'criada_em'>[], eu: Id | undefined): { para?: Id; para_cargo?: Cargo } {
  const t = v.filter((x) => x.de.id === eu && (x.para ? x.para.id !== eu : x.para_cargo)).sort((a, b) => Date.parse(b.criada_em) - Date.parse(a.criada_em))[0];
  return !t ? {} : t.para ? { para: t.para.id } : { para_cargo: t.para_cargo! };
}
/** Para quem passei o dia da última vez. */
export const quemRecebe = (v: Pick<Passagem, 'de' | 'para' | 'criada_em'>[], eu: Id | undefined): Id | undefined =>
  v.filter((p) => p.de.id === eu && p.para.id !== eu).sort((a, b) => Date.parse(b.criada_em) - Date.parse(a.criada_em))[0]?.para.id;

/** Marca como feita O recado já vem com Desfazer. Devolve se deu certo. */
export async function conclui(t: Tarefa, depois: () => void): Promise<boolean> {
  try {
    await marca(t, true);
    depois();
    avisos.mostra(`Feito: ${t.texto}`);
    return true;
  } catch (e) {
    avisos.ruim(recado(e));
    return false;
  }
}
