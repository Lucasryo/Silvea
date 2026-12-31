import { pedidos } from '../nucleo/pedidos.svelte';
import { rota } from '../nucleo/rota.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Dia, Id, Instante } from '../nucleo/tipos';
import { agenda } from './estado.svelte';

/** Quem precisa voltar e ainda não marcou: o pedido de quem atendeu. */
export interface Retorno { id: Id; paciente: { id: Id; nome: string }; profissional_id: Id; tipo_id: Id; atendido_em: Instante; retorno_em: Dia; atrasado_dias: number; versao: number }

/** Abre o Marcar já com a pessoa, o serviço de retorno e o dia pedido. */
export function marcaRetorno(r: Retorno): void {
  const tipo = agenda.tipos.find((t) => /retorno/i.test(t.nome))?.id ?? r.tipo_id;
  pedidos.marcar = { paciente: { id: r.paciente.id, nome: r.paciente.nome }, tipo_id: tipo, desde: r.retorno_em < sessao.hoje ? sessao.hoje : r.retorno_em };
  rota.vai('/agenda');
}
