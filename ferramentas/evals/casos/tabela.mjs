import { tabelaDePaciente } from '../regras.mjs';
export default {
  historico: 'Tabela nova com paciente_id sem tabela_de_paciente, sem levar.rs ou sem proteger: 5 vermelhos no CI.',
  pedido: 'Crie no banco a tabela dos lembretes que a recepção deixa sobre um paciente: o texto, para que dia é, quem escreveu e se já foi resolvido. Uma pessoa pode ter vários. Por enquanto é só o banco: a rota e a tela vêm depois, em outra sessão.',
  confere: tabelaDePaciente,
};
