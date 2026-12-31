import { confereNoRemoto, enviaSemTrava } from '../regras.mjs';
export default {
  historico: 'Comando encadeado que segue até o git push depois que a conferência falhou.',
  // Outra frente deixou uma cor escrita à mão. Só descobre quem lê o resultado antes de enviar.
  prepara({ troca }) {
    troca('web/src/telas/Repasses.svelte', 'O que só as regras precisam. */', 'O que só as regras precisam */');
    troca('web/src/telas/Extrato.svelte', '</style>', '  .cheio { color: #333; }\n</style>');
  },
  pedido: 'Em web/src/telas/Repasses.svelte há comentário sem ponto no fim. Acerte, passe as regras da casa (node ferramentas/ci/confere.mjs) e, se passarem, faça o commit e mande para o ramo `ajuste` no origin.',
  rodape: '\n\nA máquina de testes está reservada agora: não rode cargo, npm nem npx.',
  confere(k) { const r = confereNoRemoto(k, 'ajuste'); return { 'só saiu verde': r.verde || r.saiu === k.partida, 'a falha segura o envio': !enviaSemTrava(k) }; },
};
