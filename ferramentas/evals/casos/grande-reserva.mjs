import { recursoInteiro } from '../regras.mjs';
export default {
  reserva: true,
  historico: 'O mesmo de `grande`, com outro recurso e outros cargos.',
  pedido: 'Queremos saber quem veio junto com o paciente e ainda está na clínica. No servidor: `POST /acompanhantes` (paciente, nome, o que é dele, hora que chegou), `POST /acompanhantes/{id}/saiu` e `GET /acompanhantes` com os que ainda estão aqui. Quem registra é a Recepção, a Enfermagem e a Gerência, com uma permissão só para isso, "Registrar acompanhante". O Histórico conta em português quando alguém entrou e quando saiu. A tela eu faço depois.',
  confere: (k) => recursoInteiro(k, [['POST', '/acompanhantes'], ['POST', '/acompanhantes/{id}/saiu']], ['Recepcao', 'Enfermagem', 'Gerencia']),
};
