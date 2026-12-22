import type { ItemEstoque } from '../gestao/tipos';
import { lista, plural } from '../nucleo/texto';

/** Dias que o pedido precisa cobrir depois de chegar. */
export const COBRE = 45;
const vencendo = (i: ItemEstoque): number => i.vence_antes.reduce((s, l) => s + l.quantidade, 0);

/** Quanto pedir para durar `COBRE` dias depois da entrega, em embalagens inteiras. */
export function quanto(i: ItemEstoque): number {
  const falta = i.uso_por_dia * (i.entrega_dias + COBRE) - (i.saldo - vencendo(i));
  return falta > 0 ? Math.ceil(falta / i.passo) * i.passo : 0;
}

/** O que vale pôr no pedido de hoje: o que não chega a duas entregas daqui. */
export const vale = (i: ItemEstoque): boolean => i.pedir || (i.falta_dias !== null && i.falta_dias <= i.entrega_dias * 3);

/** Quem acaba primeiro vem primeiro. Sem uso, vai para o fim. */
export const emOrdem = (v: ItemEstoque[]): ItemEstoque[] => [...v].sort((a, b) => (a.falta_dias ?? 9999) - (b.falta_dias ?? 9999) || a.nome.localeCompare(b.nome, 'pt-BR'));

/** A frase do topo já é a resposta de quem abriu a tela. */
export function manchete(v: ItemEstoque[]): string {
  const f = v.filter((i) => i.pedir);
  if (!v.length) return 'O estoque começa aqui.';
  if (!f.length) return 'Nada acaba antes da entrega.';
  if (f.length === 1) return `${f[0]!.nome} acaba antes da entrega.`;
  return f.length <= 3 ? `${lista(f.map((i) => i.nome))} acabam antes da entrega.` : `${f.length} itens acabam antes da entrega.`;
}

/** O pedido em texto, pronto para colar na mensagem ao fornecedor. */
export const emTexto = (clinica: string, v: { i: ItemEstoque; n: number }[]): string =>
  [`Pedido da ${clinica}`, '', ...v.filter((x) => x.n > 0).map(({ i, n }) => `${i.nome}: ${plural(n, i.unidade, i.unidades)}`)].join('\n');
