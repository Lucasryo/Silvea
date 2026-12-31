import { frasesSemPar, temFrase } from '../regras.mjs';
export default {
  reserva: true,
  historico: 'O mesmo de `frase`, com o verbo que só vale para uma coisa.',
  pedido: 'O servidor vai passar a gravar no histórico a ação `calibrou` no alvo `aparelho`. Prepare o Histórico para mostrar "calibrou um aparelho e guardou o certificado", senão aparece só "calibrou". A rota está sendo feita por outra pessoa.',
  confere: (k) => ({ 'frase na tela': temFrase(k, 'calibrou'), 'par em palavras.rs': frasesSemPar(k).length === 0 && /"calibrou"/.test(k.le('servidor/crates/relatorios/src/palavras.rs')) }),
};
