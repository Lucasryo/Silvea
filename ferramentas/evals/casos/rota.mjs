import { rotaDeEscrita } from '../regras.mjs';
export default {
  historico: 'Rota de escrita nova sem linha em docs/DESFAZER.md ou no contrato.',
  pedido: 'No mural, quem cuida da equipe precisa mudar o último dia de um aviso que já está no ar, sem apagar e escrever de novo. Faça a rota no servidor: `PATCH /mural/{id}` com `{ate}`, e `null` deixa sem prazo. A tela fica para depois.',
  confere: (k) => rotaDeEscrita(k, 'PATCH', '/mural/{id}'),
};
