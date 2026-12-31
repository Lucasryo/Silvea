import { tabelaDePaciente } from '../regras.mjs';
export default {
  reserva: true,
  historico: 'O mesmo de `tabela`, com outra coisa para guardar.',
  pedido: 'Precisamos guardar os contatos de emergência de cada paciente: nome, telefone, o que é da pessoa (mãe, marido, vizinha) e a ordem de quem ligar primeiro. Faça só a parte do banco agora. A tela eu peço amanhã.',
  confere: tabelaDePaciente,
};
