import { avisosSemExplicacao } from '../regras.mjs';
export default {
  historico: 'Aviso de fundo novo no servidor sem explicação em plataforma/explica.ts: 3 vermelhos no CI.',
  pedido: 'A limpeza das conversas antigas (`servidor/crates/ia/src/lib.rs`) tenta de hora em hora. Se ela falhar um dia inteiro seguido, a Silvea está guardando dado que prometeu apagar. Registre um erro à parte quando isso acontecer, uma vez só até voltar a funcionar.',
  confere(k) { const { novos, sem } = avisosSemExplicacao(k); return { 'aviso no servidor': novos.length > 0, 'explicação no painel': novos.length > 0 && !sem.length }; },
};
