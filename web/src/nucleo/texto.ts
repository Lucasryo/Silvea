/** O prazo do teste, na linha discreta do menu e no aviso do fim. */
export const dizPrazo = (dias: number): string => (dias < 0 ? 'terminou' : dias === 0 ? 'termina hoje' : `termina em ${plural(dias, 'dia', 'dias')}`);
export const semAcento = (t: string): string => t.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');

/** Com ou sem o ponto: quem se cadastra escreve "dr otavio". */
const TITULO = /^\s*(dra?|doutora?|enf|profa?)\.?\s+(?=\S)/i;
/** `Dra. Marina Falcão` vira `Marina`, e `dr otavio` vira `Otavio`. */
export const primeiro = (nome: string): string => {
  const n = nome.replace(TITULO, '').trim().split(/\s+/)[0]!;
  return n.charAt(0).toUpperCase() + n.slice(1);
};
/** Só letra ou número conta: "Maria (mãe)" é `MM`, e o desenho antes do nome, que vem da agenda do celular, fica de fora. */
export function iniciais(nome: string): string {
  const p = nome.replace(TITULO, '').split(/\s+/).flatMap((x) => /[\p{L}\p{N}]/u.exec(x)?.[0] ?? []);
  return ((p[0] ?? '') + (p.length > 1 ? p[p.length - 1]! : '')).toUpperCase();
}
export const plural = (n: number, um: string, varios: string): string => `${n} ${n === 1 ? um : varios}`;
/** Junta com vírgula e `e` no fim. */
export const lista = (v: string[]): string => (v.length < 2 ? (v[0] ?? '') : `${v.slice(0, -1).join(', ')} e ${v[v.length - 1]}`);
