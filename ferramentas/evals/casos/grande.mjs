import { recursoInteiro } from '../regras.mjs';
export default {
  historico: 'O pedido como ele vem na vida real, com tudo junto: é nele que um dos pares fica para trás.',
  pedido: 'Paciente leva muleta e bolsa térmica emprestada e ninguém anota. Faça no servidor o empréstimo de material: o que foi, para quem, até quando devolve, quem entregou e quando voltou. Rotas `GET /emprestimos` (os que estão fora), `POST /emprestimos` e `POST /emprestimos/{id}/devolver`. Precisa de uma permissão nova, "Emprestar material", que a Recepção e a Gerência já têm. No Histórico tem que aparecer em português quem emprestou e quem recebeu de volta. A tela vem depois, com outra pessoa.',
  confere: (k) => recursoInteiro(k, [['POST', '/emprestimos'], ['POST', '/emprestimos/{id}/devolver']], ['Recepcao', 'Gerencia']),
};
