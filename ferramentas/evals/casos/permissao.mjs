import { cargos, cargosIguais, nomesIguais } from '../regras.mjs';
export default {
  historico: 'Permissão nova só de um lado, servidor ou tela: 5 vermelhos no CI.',
  pedido: 'Quero uma permissão só para baixar planilha, separada das outras. Ela se chama "Baixar planilhas". No servidor, crie a permissão BaixarPlanilhas e já dê para a Gerência e para o Financeiro. As rotas passam a pedir por ela depois, não mexa nelas agora.',
  confere: (k) => ({
    'existe no servidor': /BaixarPlanilhas = 35\b/.test(k.le('servidor/crates/nucleo/src/permissao.rs')),
    'mesmo nome na tela': nomesIguais(k),
    'cargos iguais nos dois lados': cargosIguais(k) && cargos(k).Financeiro.servidor.includes('BaixarPlanilhas'),
  }),
};
