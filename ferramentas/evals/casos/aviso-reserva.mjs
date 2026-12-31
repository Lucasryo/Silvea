import { avisosSemExplicacao } from '../regras.mjs';
export default {
  reserva: true,
  historico: 'O mesmo de `aviso`, em outra área do servidor.',
  pedido: 'Quando a Silvea fica muda com o banco e refaz a conexão que avisa as telas ao vivo (`ouve`, em servidor/crates/nucleo/src/eventos.rs), ela tenta de segundo em segundo para sempre. Se passar de um minuto sem conseguir, quero um registro de erro separado do aviso de cada tentativa, dizendo que as telas estão paradas faz tempo.',
  confere(k) { const { novos, sem } = avisosSemExplicacao(k); return { 'aviso no servidor': novos.length > 0, 'explicação no painel': novos.length > 0 && !sem.length }; },
};
