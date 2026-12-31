import type { Dia } from '../nucleo/tipos';

/** O endereço que guarda o dia da agenda. Com um pedido esperando ("abra a lista de espera"), fica como está: nulo. */
export const enderecoDoDia = (dia: Dia, hoje: Dia, pedido: boolean): string | null => (pedido ? null : dia === hoje ? '/agenda' : `/agenda?dia=${dia}`);
