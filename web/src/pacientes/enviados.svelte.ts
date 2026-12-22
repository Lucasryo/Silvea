import { sessao } from '../nucleo/sessao.svelte';
import type { Id } from '../nucleo/tipos';
import type { Anexo } from './exames';

const PRAZO = 15 * 60_000;
/** O instante até quando quem enviou pode tirar, mesmo sem poder abrir. */
export const ate = (a: Pick<Anexo, 'enviado_em'>): number => Date.parse(a.enviado_em) + PRAZO;

/**
 * O que saiu desta tela há pouco. A recepção manda um exame e não o vê depois: sem isto, um arquivo na ficha errada
 * só voltava enquanto o recado estava no pé da tela. Some sozinho quando o prazo acaba ou a página recarrega.
 */
class Enviados {
  #l = $state.raw<Anexo[]>([]);
  guarda(novos: Anexo[]): void {
    const ids = new Set(novos.map((a) => a.id));
    this.#l = [...novos, ...this.#l.filter((a) => !ids.has(a.id))];
  }
  de(paciente: Id): Anexo[] {
    return this.#l.filter((a) => a.paciente_id === paciente && ate(a) > sessao.agora);
  }
}
export const enviados = new Enviados();
