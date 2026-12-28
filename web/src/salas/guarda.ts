import { leReais, reais } from '../nucleo/dinheiro';
import { duracao } from '../nucleo/tempo';
import { leDias, leDuracao, type Tipo } from './catalogo';
import type { Catalogo } from './catalogo.svelte';

/** As contas de cada campo do tipo, iguais na tabela, na gaveta e no primeiro dia. Devolvem o recado quando não dá. */
type Recado = string | void;
export function guardaNome(c: Catalogo, t: Tipo, x: string): Recado {
  if (x.length < 2) return 'Escreva um nome com pelo menos duas letras.';
  void c.muda('tipos', t, { nome: x }, `Agora se chama ${x}.`);
}
export function guardaDuracao(c: Catalogo, t: Tipo, x: string, poe?: (v: number | null) => Partial<Tipo>, curto = ''): Recado {
  if (!x && poe) return void c.muda('tipos', t, poe(null), `${curto} usa o tempo do tipo.`);
  const v = leDuracao(x);
  if (v === null) return 'De 5 minutos a 12 horas. Escreva 45 ou 1h30.';
  void c.muda('tipos', t, poe ? poe(v) : { duracao_min: v }, `${t.nome}${curto && ` com ${curto}`}: ${duracao(v)}. O que já está marcado não muda.`);
}
export const SO_O_VALOR = 'Escreva só o valor, como 400 ou 80,50.';
/** Falso quando o servidor não aceitou: a tela já voltou atrás e já disse por quê. */
export function mudaPreco(c: Catalogo, t: Tipo, v: number | null): Promise<boolean> {
  // Apagado ou zerado sem querer volta no mesmo recado.
  const antes = t.preco;
  const volta = antes ? (): void => {
    const agora = c.em('tipos').find((y) => y.id === t.id);
    if (agora) void c.muda('tipos', agora, { preco: antes }, `${t.nome}: ${reais(antes)} de novo.`);
  } : undefined;
  if (v === null) return c.muda('tipos', t, { preco: null }, `${t.nome} ficou sem preço. Era ${antes ? reais(antes) : 'sem custo'}.`, volta);
  return c.muda('tipos', t, { preco: v }, v ? `${t.nome}: ${reais(v)}.` : `${t.nome} não é cobrado.${antes ? ` Era ${reais(antes)}.` : ''}`, v ? undefined : volta);
}
export function guardaPreco(c: Catalogo, t: Tipo, x: string): Recado {
  const v = x ? leReais(x) : null;
  if (x && v === null) return SO_O_VALOR;
  void mudaPreco(c, t, v);
}
export function guardaDias(c: Catalogo, t: Tipo, x: string): Recado {
  const v = leDias(x);
  if (v === undefined) return 'De 1 a 730 dias, ou vazio para não ter retorno.';
  void c.muda('tipos', t, { retorno_dias: v }, v ? `${t.nome} pede volta em ${v} dias.` : `${t.nome} não pede volta.`);
}
