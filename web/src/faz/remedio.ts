import { semAcento } from '../nucleo/texto';
import type { Medicamento } from '../nucleo/tipos';

/** "1.000 mg", "1 g", "250 mg/5 ml": tudo vira miligrama, por comprimido ou por ml. */
interface Tamanho { mg: number; ml: boolean; outra: string }
const NUM = (t: string): number => Number(t.replace(/\.(?=\d{3}\b)/g, '').replace(',', '.'));
function tamanho(t: string): Tamanho | null {
  const m = /(\d[\d.,]*)\s*(mg|mcg|g|ui|%)?(?![a-z])(?:\s*\/\s*(\d*[\d.,]*)\s*(ml|g|dose|gota)\b)?/.exec(semAcento(t));
  if (!m) return null;
  const un = m[2] ?? 'mg';
  const n = NUM(m[1]!.replace(/[.,]$/, '')) * (un === 'g' ? 1000 : un === 'mcg' ? 0.001 : 1);
  return { mg: n / (m[4] === 'ml' && m[3] ? NUM(m[3]) || 1 : 1), ml: m[4] === 'ml', outra: un === 'ui' || un === '%' ? un : '' };
}
const base = (t: string): string => semAcento(t).split(/\s+\d|,/)[0]!.trim();
const FORMA: [RegExp, RegExp][] = [
  [/\bcomprimidos?\b/, /^comprimido/], [/\bcapsulas?\b/, /^capsula/], [/\bgotas?\b/, /^gota|^ml/], [/\d ?ml\b/, /^ml/], [/\bjatos?\b|\bpuffs?\b/, /^jato|^dose/], [/\bsaches?\b/, /^sache/],
];

/**
 * Quais remédios do catálogo cabem no que foi dito. Um só: é ele. Vários: quem escolhe é a pessoa, porque o tamanho
 * do comprimido muda a dose. Nunca troca o remédio por outro de nome parecido.
 */
export function noCatalogo(nome: string, como: string, itens: Medicamento[]): Medicamento[] {
  const b = base(nome);
  const mesmos = itens.filter((m) => base(m.nome) === b);
  let v = mesmos.length ? mesmos : itens.filter((m) => base(m.nome).startsWith(`${b} `) && !base(m.nome).startsWith(`${b} com `));
  const t = tamanho(nome.slice(b.length));
  if (t) v = v.filter((m) => {
    const x = tamanho(m.nome);
    return x && Math.abs(x.mg - t.mg) < 0.0001 && x.outra === t.outra && (x.ml === t.ml || !/[/]/.test(nome));
  });
  const c = semAcento(como);
  const f = FORMA.find(([r]) => r.test(c));
  if (f && v.length > 1) {
    const dela = v.filter((m) => f[1].test(semAcento(m.unidade)));
    if (dela.length) v = dela;
  }
  // "Dipirona 1 g" é o comprimido comum; o efervescente, quem quer diz.
  const comuns = v.filter((m) => !m.nome.includes(','));
  return t && v.length > 1 && comuns.length === 1 ? comuns : v;
}
