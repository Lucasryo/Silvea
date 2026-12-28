import { leNumero } from '../numero';

/** "1.000", "12.500": ponto seguido de três algarismos é milhar. "0.125" não: ninguém escreve milhar começando em zero. */
const MILHAR = /^[1-9]\d{0,2}(?:\.\d{3})+$/;

/**
 * Miligramas como está na caixa do remédio, onde "1.000" é mil. Só vale aqui: no peso e na dose por quilo, o ponto continua
 * sendo o de quem digita no teclado numérico, e é `leNumero` que lê.
 */
export function leMg(t: string): number | null {
  const s = t.trim().replace(/\s/g, '');
  return MILHAR.test(s) ? Number(s.replace(/\./g, '')) : leNumero(s);
}

/** O número que o nome do remédio já diz: "Mesalazina 1.200 mg" é 1.200, "100 mg/ml" é 100. Na dúvida fica vazio, e a pessoa escreve. */
export function doNome(remedio: string, liquido: boolean): string {
  const m = (liquido ? /(?:^|[^\d.,])(\d[\d.,]*)\s*mg\s*\/\s*ml\b/i : /(?:^|[^\d.,])(\d[\d.,]*)\s*mg\b(?!\s*\/)/i).exec(remedio);
  // "1 200 mg", com espaço, pode ser mil e duzentos ou duzentos.
  if (!m || (/^\d{3}$/.test(m[1]!) && /\d $/.test(remedio.slice(0, m.index + m[0].indexOf(m[1]!))))) return '';
  return leMg(m[1]!) ? m[1]! : '';
}
