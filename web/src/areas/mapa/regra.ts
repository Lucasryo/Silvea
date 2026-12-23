import type { Aplicacao, Ponto } from '../tipos';

export interface Soma { produto: string; unidade: 'U' | 'ml'; total: number; n: number }
const chave = (p: Pick<Ponto, 'produto' | 'unidade'>): string => `${p.produto.trim().toLowerCase()}/${p.unidade}`;
export function somas(pontos: Ponto[]): Soma[] {
  const m = new Map<string, Soma>();
  for (const p of pontos) {
    const s = m.get(chave(p)) ?? { produto: p.produto.trim(), unidade: p.unidade, total: 0, n: 0 };
    s.total = Math.round((s.total + (p.quantidade ?? 0)) * 1000) / 1000;
    s.n++;
    m.set(chave(p), s);
  }
  return [...m.values()];
}
/** Cada produto tem um jeito de ponto, na ordem em que entrou: cheio, vazado, tracejado, quadrado. Nunca só cor. */
export const jeitoDe = (l: Soma[], p: Pick<Ponto, 'produto' | 'unidade'>): number => Math.max(0, l.findIndex((s) => chave(s) === chave(p))) % 4;
/** A de antes, para repetir: os mesmos pontos sem lote nem validade, que são de outro frasco. */
export const semLote = (a: Aplicacao, novoId: () => string): Ponto[] => a.pontos.map((p) => ({ ...p, id: novoId(), lote: null, validade: null }));
/** Escreve o lote de hoje em todo ponto daquele produto. */
export const comLote = (l: Ponto[], produto: string, lote: string | null, validade: string | null): Ponto[] => l.map((p) => (p.produto.trim().toLowerCase() === produto.trim().toLowerCase() ? { ...p, lote, validade } : p));
export function emTexto(pontos: Ponto[]): string {
  return somas(pontos).map((s) => {
    const lotes = [...new Set(pontos.filter((p) => chave(p) === chave(s) && p.lote).map((p) => p.lote))];
    return `${s.produto}, ${s.total.toLocaleString('pt-BR')} ${s.unidade} em ${s.n} ${s.n === 1 ? 'ponto' : 'pontos'}${lotes.length ? `, lote ${lotes.join(' e ')}` : ''}`;
  }).join('; ');
}
