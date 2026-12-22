/** O que uma tela pede para a outra. Passa pela memória, nunca pelo endereço: tem nome de paciente. */
export interface QuemMarcar { id: string; nome: string }
export interface ReceitaPedida { paciente: { id: string; nome: string }; atendimento_id: string | null; frases: string[] }
class Pedidos {
  marcar = $state<{ paciente: QuemMarcar | null; tipo_id?: string; desde?: string } | null>(null);
  receita = $state<ReceitaPedida | null>(null);
}
export const pedidos = new Pedidos();
