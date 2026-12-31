/** O prazo do teste, na linha discreta do menu e no aviso do fim. */
export const dizPrazo = (dias: number): string => (dias < 0 ? 'terminou' : dias === 0 ? 'termina hoje' : `termina em ${plural(dias, 'dia', 'dias')}`);
export const semAcento = (t: string): string => t.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');

const TITULO = /^(dra?\.|enf\.|prof\.|profa\.)\s+/i;
/** `Dra. Marina Falcão` vira `Marina`. */
export const primeiro = (nome: string): string => nome.replace(TITULO, '').split(' ')[0] ?? nome;
/** Só letra ou número conta: "Maria (mãe)" é `MM`, e o desenho antes do nome, que vem da agenda do celular, fica de fora. */
export function iniciais(nome: string): string {
  const p = nome.replace(TITULO, '').split(/\s+/).flatMap((x) => /[\p{L}\p{N}]/u.exec(x)?.[0] ?? []);
  return ((p[0] ?? '') + (p.length > 1 ? p[p.length - 1]! : '')).toUpperCase();
}
export const plural = (n: number, um: string, varios: string): string => `${n} ${n === 1 ? um : varios}`;
/** Junta com vírgula e `e` no fim. */
export const lista = (v: string[]): string => (v.length < 2 ? (v[0] ?? '') : `${v.slice(0, -1).join(', ')} e ${v[v.length - 1]}`);

const JEITO = /\d+ em \d+ (?:horas|h\b)|\d+\/\d+ ?h|vez(?:es)? (?:ao|por) dia|de manhã|à noite|ao deitar|por \d+ (?:dias|semanas|meses)|comprimido|cápsula|gotas|se dor/i;
const SOLTO = /^\s*(?!(?:mant|suspen|aument|reduz|diminu|troc|tom|us[ao]|beb|água|agua|dieta|dose|evit|continu|par[ao])\p{L}*)(\p{L}[\p{L}-]{3,}(?:\s+\p{L}[\p{L}-]*)?\s+\d[\d.,]*\s*(?:mg|mcg|ui|ml|g)\b)[\s,:]*(.+)$/iu;
/** "Ibuprofeno 400 mg de 8 em 8 horas": remédio escrito sem verbo. Pede dose e jeito de tomar, para não confundir com resultado de exame. */
export function remedioSolto(frase: string): { nome: string; como: string } | null {
  const m = SOLTO.exec(frase);
  return m && JEITO.test(m[2]!) ? { nome: m[1]!.trim(), como: m[2]!.replace(/[.;]\s*$/, '').trim() } : null;
}
