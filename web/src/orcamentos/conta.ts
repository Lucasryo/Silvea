/** A conta do orçamento enquanto ele é montado. É prévia: quem soma de verdade é o servidor. */
import { parteDe } from '../nucleo/dinheiro';
import type { Detalhe } from '../dinheiro/tipos';
import type { Centavos, Id } from '../nucleo/tipos';

export interface ItemMontado { chave: string; procedimento_id: Id | null; descricao: string; detalhe: Detalhe; preco: Centavos; quantidade: number }
/** Desconto por porcentagem acompanha os itens. Em valor, fica parado. */
export type Desconto = { tipo: 'cento'; v: number } | { tipo: 'valor'; v: Centavos };

/** `passou` é o quanto o desconto vai além do total: com ele, a conta não segue. */
export function soma(itens: Pick<ItemMontado, 'preco' | 'quantidade'>[], d: Desconto): { total: Centavos; desconto: Centavos; pagar: Centavos; passou: Centavos } {
  const total = itens.reduce((t, x) => t + x.preco * x.quantidade, 0);
  const pedido = d.tipo === 'cento' ? parteDe(total, d.v) : d.v;
  const desconto = Math.min(total, pedido);
  return { total, desconto, pagar: total - desconto, passou: pedido - desconto };
}
/** Um nome para o orçamento a partir do que entrou. */
export function batiza(itens: Pick<ItemMontado, 'descricao' | 'quantidade'>[]): string {
  const um = (x: (typeof itens)[number]): string => {
    // `Fisioterapia, 1 sessão` dez vezes é `Fisioterapia, 10 sessões`.
    const m = /^(.*), 1 sessão$/.exec(x.descricao);
    return m ? `${m[1]}, ${x.quantidade} ${x.quantidade === 1 ? 'sessão' : 'sessões'}` : x.quantidade > 1 ? `${x.descricao}, ${x.quantidade} vezes` : x.descricao;
  };
  if (!itens.length) return '';
  const t = itens.length === 1 ? um(itens[0]!) : itens.length === 2 ? `${um(itens[0]!)} e ${um(itens[1]!)}` : `${um(itens[0]!)} e mais ${itens.length - 1}`;
  return t.length <= 160 ? t : `${t.slice(0, 157)}...`;
}
