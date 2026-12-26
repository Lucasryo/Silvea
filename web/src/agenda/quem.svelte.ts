import { SvelteMap } from 'svelte/reactivity';
import { le } from '../nucleo/api';
import type { Dia, Id, Instante, Situacao } from '../nucleo/tipos';
import type { DaFicha } from './servico';

/** Com quem se está falando: o que já tem pela frente, a última vez que veio e as faltas do ano. */
export interface QuemE {
  proximos: { id: Id; inicio: Instante; profissional_id: Id; tipo_id: Id; situacao: Situacao; serie_id?: Id }[];
  faltas_ano: number; desmarcou_ano: number; veio_ano: number;
  ultima_visita: Dia | null; ultima_com: Id | null;
  aceita_mensagem: boolean; telefone: string | null;
  /** Quem paga pela ficha. Nulo é particular; sem `id`, a clínica ainda não cadastrou o convênio. Só para quem marca. */
  convenio?: DaFicha | null;
}
const VALE = 60_000;

class QuemSao {
  #m = new SvelteMap<Id, QuemE>();
  #quando = new Map<Id, number>();
  de(id: Id | undefined): QuemE | undefined {
    return id ? this.#m.get(id) : undefined;
  }
  /** Lê de novo depois de um minuto: a pessoa pode ter marcado outro horário. */
  async busca(id: Id, ja = false): Promise<QuemE | undefined> {
    if (!ja && Date.now() - (this.#quando.get(id) ?? 0) < VALE) return this.#m.get(id);
    this.#quando.set(id, Date.now());
    try {
      const q = await le<QuemE>(`/agenda/quem/${id}`);
      this.#m.set(id, q);
      return q;
    } catch {
      this.#quando.delete(id);
      return undefined;
    }
  }
}
export const quemSao = new QuemSao();
