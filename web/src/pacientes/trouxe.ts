import type { Trazido } from '../atendimento/linha';
import type { Alergia } from '../nucleo/tipos';
import { lista, plural } from '../nucleo/texto';

export interface Trouxe { remedios: Trazido[]; avisos: Trazido[]; alergias: Alergia[]; ultima: Trazido | null; t: string; sub: string }
/** O que quem atende precisa ver antes de tudo, do que veio do outro sistema. Nulo quando não veio nada que ele leia. */
export function trouxeDe(itens: Trazido[], alergias: Alergia[]): Trouxe | null {
  const de = (t: Trazido['tipo']): Trazido[] => itens.filter((x) => x.tipo === t);
  const remedios = de('remedio'), avisos = de('anotacao'), ultima = de('evolucao')[0] ?? null;
  const conferir = alergias.filter((a) => a.trazida && !a.conferida);
  if (!remedios.length && !avisos.length && !ultima && !conferir.length) return null;
  const resto = [conferir.length && `${plural(conferir.length, 'alergia', 'alergias')} a conferir`, avisos.length && plural(avisos.length, 'anotação', 'anotações'), ultima && 'última evolução'].filter((x): x is string => Boolean(x));
  return { remedios, avisos, alergias: conferir, ultima, t: remedios.length ? `Usava ${remedios.map((r) => r.texto.trim()).join('; ')}` : 'Veio do outro sistema', sub: resto.length ? lista(resto) : 'Veio do outro sistema' };
}
