import { SvelteMap } from 'svelte/reactivity';
import { le } from '../nucleo/api';
import type { Id, Paciente } from '../nucleo/tipos';

/** Fichas vistas há pouco, só na memória desta página. */
class Fichas {
  #m = new SvelteMap<Id, Paciente>();
  #indo = new Set<Id>();
  de(id: Id): Paciente | undefined {
    return this.#m.get(id);
  }
  poe(p: Paciente): void {
    this.#m.set(p.id, p);
  }
  esquece(id: Id): void {
    this.#m.delete(id);
  }
  async traz(id: Id): Promise<Paciente> {
    const p = await le<Paciente>(`/pacientes/${id}`);
    this.poe(p);
    return p;
  }
  busca(id: Id): void {
    if (this.#indo.has(id)) return;
    this.#indo.add(id);
    le<Paciente>(`/pacientes/${id}`)
      .then((p) => this.#m.set(id, p))
      .catch(() => {})
      .finally(() => setTimeout(() => this.#indo.delete(id), 30_000));
  }
}
export const fichas = new Fichas();
