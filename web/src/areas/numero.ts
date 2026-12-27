/** Número como a pessoa escreve: vírgula ou ponto, com ou sem espaço. Nulo é vazio; NaN é o que não dá para ler. */
export function leNumero(t: string): number | null {
  const s = t.trim().replace(/\s/g, '');
  if (!s) return null;
  // "1.250,5" tem ponto de milhar; "72.4" é o ponto de quem digita no teclado numérico.
  const n = s.includes(',') ? s.replace(/\./g, '').replace(',', '.') : s;
  return /^-?\d*\.?\d+\.?$|^-?\d+\.?$/.test(n) ? Number(n) : NaN;
}
/** Altura se guarda em centímetros. "1,72" é a mesma altura dita em metros: vira 172. Nulo é o que não está em metros. */
export function deMetros(campo: string, t: string): number | null {
  const n = campo === 'altura' && /[.,]/.test(t) ? leNumero(t) : null;
  return n !== null && n >= 0.3 && n <= 2.6 ? Math.round(n * 1000) / 10 : null;
}
/** Sem zero sobrando no fim: 72, 72,4. Com `casas`, no máximo tantas. */
export function escreve(n: number | null | undefined, casas = 2): string {
  if (n === null || n === undefined || Number.isNaN(n)) return '';
  return n.toLocaleString('pt-BR', { maximumFractionDigits: casas });
}
/** Com as casas certas, para coluna que se compara. */
export const fixo = (n: number, casas = 0): string => n.toLocaleString('pt-BR', { minimumFractionDigits: casas, maximumFractionDigits: casas });
/** "+1,2" ou "-0,8": a diferença para a vez de antes. Vazio quando não mudou. */
export function diferenca(agora: number, antes: number, casas = 1): string {
  const d = Number((agora - antes).toFixed(casas));
  return d ? `${d > 0 ? '+' : '-'}${escreve(Math.abs(d), casas)}` : '';
}
