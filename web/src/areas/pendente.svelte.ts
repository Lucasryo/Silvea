import { untrack } from 'svelte';
import type { Id } from '../nucleo/tipos';
import type { ParteId } from './sistemas';

/** O que foi preenchido dentro da consulta e ainda não virou registro: a ficha de medidas, o mapa de aplicação. */
export interface Pendente {
  id: string;
  nome: string;
  /** A parte da consulta onde ela mora. */
  parte: ParteId | null;
  /** O que falta para dar para guardar. Vazio, guarda num toque. */
  falta: string;
  guarda: () => Promise<unknown>;
  larga: () => void;
}
/**
 * Enquanto houver um destes, a consulta não encerra: guardar ou deixar de fora é escolha de quem preencheu.
 * Quem avisa é um `$effect` da ficha: ele escreve aqui sem passar a depender da lista, senão se chamaria de novo sem fim.
 */
class Pendentes {
  #l = $state.raw<{ atendimento: Id; p: Pendente }[]>([]);
  de(atendimento: Id): Pendente[] {
    return this.#l.filter((x) => x.atendimento === atendimento).map((x) => x.p);
  }
  poe(atendimento: Id, p: Pendente): void {
    const l = untrack(() => this.#l);
    const i = l.findIndex((x) => x.atendimento === atendimento && x.p.id === p.id);
    this.#l = i < 0 ? [...l, { atendimento, p }] : l.with(i, { atendimento, p });
  }
  tira(atendimento: Id, id: string): void {
    const l = untrack(() => this.#l);
    if (l.some((x) => x.atendimento === atendimento && x.p.id === id)) this.#l = l.filter((x) => x.atendimento !== atendimento || x.p.id !== id);
  }
}
export const pendentes = new Pendentes();
