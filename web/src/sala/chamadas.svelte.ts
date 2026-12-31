import { pal } from '../areas/palavras.svelte';
import { vigia } from '../dinheiro/fonte.svelte';
import { le, pede, recado } from '../nucleo/api';
import { avisos } from '../nucleo/avisos.svelte';
import { uuid7 } from '../nucleo/id';
import { sessao } from '../nucleo/sessao.svelte';
import type { Id, Instante } from '../nucleo/tipos';

export interface Chamada { id: Id; compromisso_id: Id; sala: string | null; quando: Instante; por: string; vezes: number }

/** Quem foi chamado hoje, igual para toda a equipe: a recepção vê quando quem atende chamou. */
class Chamadas {
  de = $state.raw<ReadonlyMap<Id, Chamada>>(new Map());
  /** Há televisão ligada na sala. Sem ela, chamar só avisa a equipe, e a tela não diz outra coisa. */
  televisao = $state(false);
  #donos = 0;
  #para: (() => void) | undefined;

  /** Para `$effect`: busca e fica ouvindo enquanto alguma tela usar. */
  usa = (): (() => void) => {
    if (++this.#donos === 1) {
      void this.busca();
      void this.olhaTelas();
      this.#para = vigia(['chamada'], () => void this.busca());
    }
    return () => {
      if (--this.#donos === 0) this.#para?.();
    };
  };
  async busca(): Promise<void> {
    try {
      this.de = new Map((await le<{ itens: Chamada[] }>('/chamadas')).itens.map((c) => [c.compromisso_id, c]));
    } catch {
      /* chamar é ajuda: a agenda não para por causa dela */
    }
  }
  async olhaTelas(): Promise<void> {
    if (!sessao.pode('MovimentarFila')) return;
    try {
      this.televisao = (await le<{ itens: unknown[] }>('/telas')).itens.length > 0;
    } catch {
      /* fica como estava */
    }
  }
  async chama(compromisso_id: Id, nome: string): Promise<void> {
    try {
      const c = await pede<Chamada>('POST', '/chamadas', { id: uuid7(), compromisso_id }, { repete: true });
      this.de = new Map(this.de).set(compromisso_id, c);
      avisos.mostra(this.televisao ? `${nome} na tela da sala` : pal.sozinho ? `Quem acompanha pelo celular já vê que é a vez de ${nome}` : `A equipe já vê que é a vez de ${nome}`, () => void this.tira(c), 'Tirar');
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  async tira(c: Chamada): Promise<void> {
    try {
      await pede('POST', `/chamadas/${c.id}/tirar`);
      await this.busca();
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
}
export const chamadas = new Chamadas();
