import { rotaDeEscrita } from '../regras.mjs';
export default {
  reserva: true,
  historico: 'O mesmo de `rota`, nas tarefas.',
  pedido: 'Quem pediu uma tarefa por engano não consegue tirar. Faça no servidor `DELETE /tarefas/{id}`: só quem pediu ou quem cuida da equipe, e só enquanto ela não foi feita. A tela é com outra pessoa.',
  confere: (k) => rotaDeEscrita(k, 'DELETE', '/tarefas/{id}'),
};
