import { semAcento } from '../../nucleo/texto';
import type { Dose } from '../tipos';

export interface Vacina { nome: string; doses: Dose[]; proxima: string | null }
/** Junta as doses da mesma vacina. O que vale para a próxima é a dose mais nova: a data que a antiga pedia já foi atendida. */
export function porVacina(l: Dose[]): Vacina[] {
  const m = new Map<string, Dose[]>();
  for (const d of [...l].sort((a, b) => b.aplicada_em.localeCompare(a.aplicada_em))) {
    const k = semAcento(d.vacina.trim());
    m.set(k, [...(m.get(k) ?? []), d]);
  }
  return [...m.values()].map((doses) => ({ nome: doses[0]!.vacina, doses, proxima: doses[0]!.proxima_em })).sort((a, b) => (a.proxima ?? '9').localeCompare(b.proxima ?? '9') || a.nome.localeCompare(b.nome));
}
export const proximaDose = (l: Dose[]): Vacina | undefined => porVacina(l).find((v) => v.proxima);
