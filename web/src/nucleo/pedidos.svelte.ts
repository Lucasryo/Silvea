/** O que uma tela pede para a outra. Passa pela memória, nunca pelo endereço: tem nome de paciente. */
export interface QuemMarcar { id: string; nome: string }
export interface ReceitaPedida { paciente: { id: string; nome: string }; atendimento_id: string | null; frases: string[] }
class Pedidos {
  marcar = $state<{ paciente: QuemMarcar | null; tipo_id?: string; desde?: string; vaga?: { profissional_id: string; inicio: string } } | null>(null);
  /** Um compromisso que vai mudar de horário: a agenda abre já escolhendo o lugar. */
  muda = $state<string | null>(null);
  /** A consulta aberta de quem saiu para a arcada: é o caminho de volta. */
  consulta = $state<{ id: string; paciente: string } | null>(null);
  receita = $state<ReceitaPedida | null>(null);
  /** Abrir o fechamento do dia assim que a tela de hoje aparecer. */
  fecha = $state(false);
  /** O caixa já filtrado pelas parcelas desta pessoa. */
  caixa = $state<string | null>(null);
  /** Escrever um recado citando este paciente. */
  recado = $state<QuemMarcar | null>(null);
}
export const pedidos = new Pedidos();
