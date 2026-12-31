import { cargos, cargosIguais, nomesIguais } from '../regras.mjs';
export default {
  reserva: true,
  historico: 'O mesmo de `permissao`, mudando o que um cargo já traz.',
  pedido: 'A enfermagem precisa abrir os documentos do paciente e hoje recebe 403 no servidor. Faça o cargo Enfermagem já nascer com essa permissão, para ninguém ter que dar de pessoa em pessoa.',
  confere: (k) => ({
    'servidor deu': cargos(k).Enfermagem.servidor.includes('VerDocumentos'),
    'mesmo nome na tela': nomesIguais(k),
    'cargos iguais nos dois lados': cargosIguais(k),
  }),
};
