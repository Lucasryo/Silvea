import lago from './fundos/lago.avif';
import luz from './fundos/luz.avif';
import mar from './fundos/mar.avif';
import nuvem from './fundos/nuvem.avif';
import praia from './fundos/praia.avif';
import serra from './fundos/serra.avif';

/** Os lugares das capas, com a lente aberta. A origem está em `pecas/capas/ORIGEM.md`. */
const FOTOS = { mar, lago, luz, praia, serra, nuvem } as const;
export type Lugar = keyof typeof FOTOS;
export type Fundo = Lugar | 'dia' | 'liso';
export const FUNDOS: { v: Fundo; t: string }[] = [
  { v: 'dia', t: 'Acompanha o dia' }, { v: 'mar', t: 'Nascer do sol' }, { v: 'luz', t: 'Manhã no mar' }, { v: 'lago', t: 'Lago' },
  { v: 'praia', t: 'Praia' }, { v: 'nuvem', t: 'Fim de tarde' }, { v: 'serra', t: 'Serra' }, { v: 'liso', t: 'Sem foto' },
];
/** A luz da foto anda com a hora: nascer do sol cedo, mar claro, tarde no lago, nuvem dourada, serra à noite. */
export const lugarDaHora = (min: number): Lugar => (min < 300 ? 'serra' : min < 570 ? 'mar' : min < 840 ? 'luz' : min < 1020 ? 'lago' : min < 1140 ? 'nuvem' : 'serra');
export const lugarDe = (f: Fundo, min: number): Lugar | null => (f === 'liso' ? null : f === 'dia' ? lugarDaHora(min) : f);
export const fotoDe = (l: Lugar): string => FOTOS[l];
