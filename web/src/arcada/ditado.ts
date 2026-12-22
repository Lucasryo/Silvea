/** Lê o exame escrito ou ditado, por regras: número do dente, o que tem e em qual face. */
import { semAcento } from '../nucleo/texto';
import type { FaceDente } from '../nucleo/tipos';
import type { Certeza, Dentes, Marca } from './dados';

const UNI: Record<string, number> = { um: 1, dois: 2, tres: 3, quatro: 4, cinco: 5, seis: 6, sete: 7, oito: 8 };
const DEZ: Record<string, number> = { onze: 11, doze: 12, treze: 13, quatorze: 14, catorze: 14, quinze: 15, dezesseis: 16, dezessete: 17, dezoito: 18, vinte: 20, trinta: 30, quarenta: 40 };
const FACE: [RegExp, FaceDente][] = [[/oclus|incis|mastig/, 'O'], [/vestib/, 'V'], [/lingu|palat/, 'L'], [/mesia/, 'M'], [/dista/, 'D']];
/** "Sem cárie" não é cárie. O negado vem antes de tudo. */
const TEM: [RegExp, Achado['e']][] = [
  [/\bsem (carie|nada|alterac)|higid|sadio|normal/, 'ok'],
  [/ausente|falta|extraid/, 'falta'],
  [/nervo|polpa/, 'polpa'],
  [/quebr|fratur|trinc/, 'trinca'],
  [/implante/, 'impl'],
  [/cari/, 'carie'],
  [/restaur/, 'rest'],
  [/canal/, 'canal'],
  [/coroa/, 'coroa'],
];
export interface Achado { id: string; n: number; e: Exclude<Marca, 'ponte'> | 'carie' | 'rest' | 'ok'; f: FaceDente[]; certeza: Certeza }

export function entende(texto: string): Achado[] {
  const s = semAcento(texto)
    .replace(/\b(vinte|trinta|quarenta) e (um|dois|tres|quatro|cinco|seis|sete|oito)\b/g, (_, a: string, b: string) => String(DEZ[a]! + UNI[b]!))
    .replace(/\b(um|dois|tres|quatro) (um|dois|tres|quatro|cinco|seis|sete|oito)\b/g, (_, a: string, b: string) => `${UNI[a]}${UNI[b]}`)
    .replace(/\b[a-z]+\b/g, (w) => (DEZ[w] && DEZ[w] < 20 ? String(DEZ[w]) : w));
  const m = [...s.matchAll(/(?<!\d)([1-4][1-8])(?!\d)/g)];
  const r: Achado[] = [];
  m.forEach((x, i) => {
    const t = s.slice(x.index + 2, m[i + 1]?.index);
    const n = Number(x[1]);
    const e = TEM.find((q) => q[0].test(t))?.[1];
    if (!e) return;
    const naFace = e === 'carie' || e === 'rest';
    const f = naFace ? FACE.filter((q) => q[0].test(t)).map((q) => q[1]) : [];
    // Não disse a face: supõe a de cima e avisa que é para conferir.
    const chute = naFace && !f.length;
    if (chute) f.push('O');
    const ja = r.find((q) => q.n === n && q.e === e);
    if (ja) ja.f = [...new Set([...ja.f, ...f])];
    else r.push({ id: `${n}${e}`, n, e, f, certeza: chute ? 'média' : 'alta' });
  });
  return r;
}

/** Põe na boca o que a pessoa conferiu. */
export function junta(dentes: Dentes, l: Achado[]): Dentes {
  const d = { ...dentes };
  for (const { n, e, f } of l) {
    const { nota, falta: _, ...antes } = d[n] ?? {};
    const guarda = nota ? { nota } : {};
    if (e === 'ok') d[n] = guarda;
    else if (e === 'falta') d[n] = { ...guarda, falta: 1 };
    else if (e === 'impl') d[n] = { ...guarda, falta: 1, impl: 1 };
    else if (e === 'carie' || e === 'rest') d[n] = { ...antes, ...guarda, f: { ...antes.f, ...Object.fromEntries(f.map((x) => [x, e])) } };
    else d[n] = { ...antes, ...guarda, [e]: 1 };
  }
  return d;
}
