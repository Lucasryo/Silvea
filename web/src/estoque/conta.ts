import type { ItemEstoque } from '../gestao/tipos';
import { lista, plural } from '../nucleo/texto';
import type { Dia } from '../nucleo/tipos';

/** Dias que o pedido precisa cobrir depois de chegar. */
export const COBRE = 45;
const vencendo = (i: ItemEstoque): number => i.vence_antes.reduce((s, l) => s + l.quantidade, 0);

/** Quanto pedir para durar `COBRE` dias depois da entrega, em embalagens inteiras. */
export function quanto(i: ItemEstoque): number {
  const falta = i.uso_por_dia * (i.entrega_dias + COBRE) - (i.saldo - vencendo(i));
  if (falta > 0) return Math.ceil(falta / i.passo) * i.passo;
  // Acabou e ninguém usou no mês: não há conta a fazer, mas o item zerado entra no pedido com uma embalagem.
  return i.pedir && !i.saldo ? i.passo : 0;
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
  if (f.every((i) => !i.saldo)) return f.length === 1 ? `${f[0]!.nome} acabou.` : f.length <= 3 ? `${lista(f.map((i) => i.nome))} acabaram.` : `${f.length} itens acabaram.`;
  const falta = f.some((i) => !i.saldo) ? ['acabou ou acaba', 'acabaram ou acabam'] : ['acaba', 'acabam'];
  if (f.length === 1) return `${f[0]!.nome} ${falta[0]} antes da entrega.`;
  return f.length <= 3 ? `${lista(f.map((i) => i.nome))} ${falta[1]} antes da entrega.` : `${f.length} itens ${falta[1]} antes da entrega.`;
}

/** O pedido em texto, pronto para colar na mensagem ao fornecedor. */
export const emTexto = (clinica: string, v: { i: ItemEstoque; n: number }[]): string =>
  [`Pedido da ${clinica}`, '', ...v.filter((x) => x.n > 0).map(({ i, n }) => `${i.nome}: ${plural(n, i.unidade, i.unidades)}`)].join('\n');

/** O número do campo serve? Diz o que falta, ou nada. Contar pode dar zero; o resto é de um para cima. */
export function porQueNao(n: number | null, conta: boolean): string {
  if (n === null || Number.isNaN(n)) return 'Diga a quantidade.';
  if (!Number.isInteger(n)) return 'Só número inteiro, sem vírgula.';
  if (n < 0) return 'A quantidade não pode ser menor que zero.';
  if (!n && !conta) return 'A quantidade começa em 1.';
  return n > 1_000_000 ? 'Confira o número: é grande demais.' : '';
}

/** A validade como vem na embalagem: `08/2028`, `08/28` ou `15/08/2028`. Só com o mês, vale até o último dia dele. */
export function leValidade(t: string): Dia | null {
  const n = /^(?:(\d{1,2})[/.\- ])?(\d{1,2})[/.\- ](\d{4}|\d{2})$/.exec(t.trim());
  if (!n) return null;
  const [mes, ano] = [Number(n[2]), Number(n[3]!.length === 2 ? `20${n[3]}` : n[3])];
  const ultimo = new Date(Date.UTC(ano, mes, 0)).getUTCDate();
  const dia = n[1] ? Number(n[1]) : ultimo;
  return mes < 1 || mes > 12 || dia < 1 || dia > ultimo ? null : `${ano}-${String(mes).padStart(2, '0')}-${String(dia).padStart(2, '0')}`;
}

/** O que falta certo no cadastro: o fornecedor vende por inteiro, e o prazo é em dias. */
export function porQueNaoCadastra(passo: number | null, dias: number | null): string {
  if (!Number.isInteger(passo) || passo! < 1 || passo! > 100000) return 'O fornecedor vende em número inteiro, de 1 em diante.';
  if (!Number.isInteger(dias) || dias! < 0 || dias! > 180) return 'Os dias para chegar são um número inteiro, de 0 a 180.';
  return '';
}
