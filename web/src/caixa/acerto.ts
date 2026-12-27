/** Corrigir um recebimento: em uma forma só, troca a forma e a taxa; em duas ou mais, divide. O total nunca muda. */
import type { Forma, Lancamento } from '../dinheiro/tipos';
import type { Centavos } from '../nucleo/tipos';
import { temTaxa } from './rio';

export interface Parte { forma: Forma | null; valor: Centavos | null; taxa: Centavos | null }
type Conta = Pick<Lancamento, 'valor' | 'tipo' | 'versao' | 'forma' | 'taxa'>;

/** Quanto fica em cada forma. A última leva o resto, que é negativo ou zero quando as outras já passaram do total. */
export function valores(partes: Parte[], total: Centavos): Centavos[] {
  const v = partes.slice(0, -1).map((p) => p.valor ?? 0);
  return [...v, total - v.reduce((s, x) => s + x, 0)];
}
const taxaDe = (p: Parte, tipo: Lancamento['tipo']): Centavos => (tipo === 'entrada' && temTaxa(p.forma) ? (p.taxa ?? 0) : 0);

/** O que falta dizer, ou vazio quando dá para guardar. */
export function confereAcerto(partes: Parte[], l: Conta, motivo: string): string {
  const v = valores(partes, l.valor);
  if (partes.some((p) => !p.forma)) return 'Escolha a forma.';
  if (partes.slice(0, -1).some((p) => !p.valor)) return 'Escreva quanto foi em cada forma.';
  if (v.at(-1)! <= 0) return 'As outras formas já somam o valor inteiro.';
  if (partes.some((p, i) => taxaDe(p, l.tipo) > v[i]!)) return 'A taxa passou do valor.';
  if (partes.length === 1 && partes[0]!.forma === l.forma && taxaDe(partes[0]!, l.tipo) === l.taxa) return 'Mude a forma ou a taxa.';
  return motivo.trim().length < 5 ? 'Conte o motivo em poucas palavras.' : '';
}
export function pedidoDoAcerto(partes: Parte[], l: Conta, motivo: string): { rota: 'forma' | 'dividir'; corpo: object } {
  const v = valores(partes, l.valor);
  const base = { versao: l.versao, motivo: motivo.trim() };
  const limpas = partes.map((p, i) => ({ forma: p.forma, valor: v[i], taxa: taxaDe(p, l.tipo) }));
  if (limpas.length > 1) return { rota: 'dividir', corpo: { ...base, partes: limpas } };
  return { rota: 'forma', corpo: { ...base, forma: limpas[0]!.forma, taxa: limpas[0]!.taxa } };
}
