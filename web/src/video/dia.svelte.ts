/** Quem de hoje é por vídeo e quem já está na sala, para a lista de quem atende. Só baixa com o módulo ligado. */
import { le } from '../nucleo/api';
import { aoVivo } from '../nucleo/sessao.svelte';
import type { Id } from '../nucleo/tipos';

interface Item { compromisso_id: Id; aceitou: boolean; comecou: boolean; na_sala: boolean; acabou: boolean }
class Dia {
  itens = $state.raw(new Map<Id, Item>());
  #t: ReturnType<typeof setTimeout> | undefined;
  async #busca(): Promise<void> {
    try {
      this.itens = new Map((await le<{ itens: Item[] }>('/videos')).itens.map((x) => [x.compromisso_id, x]));
    } catch {
      /* fica com o que já se sabia */
    }
  }
  /** O aviso chega na hora em que alguém entra. Quem saiu sem avisar some na volta do minuto. */
  segue(): () => void {
    void this.#busca();
    const volta = setInterval(() => !document.hidden && void this.#busca(), 45_000);
    const solta = aoVivo.ouve('mudou', (d) => {
      if ((d as { tipo: string }).tipo !== 'video') return;
      clearTimeout(this.#t);
      this.#t = setTimeout(() => void this.#busca(), 300);
    });
    return () => {
      clearInterval(volta);
      clearTimeout(this.#t);
      solta();
    };
  }
}
export const videosDeHoje = new Dia();
