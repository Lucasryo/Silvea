/** Cada profissional tem uma pasta de cor, como na estante de prontuários. A ordem da equipe decide, e a cor nunca fala sozinha: o nome vem junto. */
import type { Id } from '../nucleo/tipos';
import { agenda } from './estado.svelte';

export function pasta(prof: Id | null | undefined): string {
  const i = agenda.profissionais.findIndex((p) => p.id === prof);
  return i < 0 ? 'var(--tinta-3)' : `var(--pasta-${(i % 8) + 1})`;
}
