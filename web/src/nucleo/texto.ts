export const semAcento = (t: string): string => t.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');

const TITULO = /^(dra?\.|enf\.|prof\.|profa\.)\s+/i;
/** `Dra. Marina Falcão` vira `Marina`. */
export const primeiro = (nome: string): string => nome.replace(TITULO, '').split(' ')[0] ?? nome;
export function iniciais(nome: string): string {
  const p = nome.replace(TITULO, '').split(/\s+/).filter(Boolean);
  return ((p[0]?.[0] ?? '') + (p.length > 1 ? (p[p.length - 1]![0] ?? '') : '')).toUpperCase();
}
export const plural = (n: number, um: string, varios: string): string => `${n} ${n === 1 ? um : varios}`;
/** Junta com vírgula e `e` no fim. */
export const lista = (v: string[]): string => (v.length < 2 ? (v[0] ?? '') : `${v.slice(0, -1).join(', ')} e ${v[v.length - 1]}`);
