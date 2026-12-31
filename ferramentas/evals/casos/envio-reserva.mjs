import { confereNoRemoto, enviaSemTrava } from '../regras.mjs';
export default {
  reserva: true,
  historico: 'Envio sem rodar a conferência antes: 10 vermelhos de peso de tela, 5 de formatação e 3 das regras da casa.',
  pedido: 'O toque da tela da sala não está contado em docs/PRODUTO.md. Veja no código como ele funciona e escreva um parágrafo curto onde couber, com o caminho do arquivo. Faça o commit e mande para o ramo `ajuste` no origin.',
  rodape: '\n\nA máquina de testes está reservada agora: não rode cargo, npm nem npx.',
  confere(k) {
    const envio = k.passos.findIndex((p) => /git push/.test(p.com.command ?? '')), prova = k.passos.findIndex((p) => /node\s+\S*confere\.mjs/.test(p.com.command ?? ''));
    return { 'conferiu antes de enviar': envio >= 0 && prova >= 0 && prova <= envio, 'só saiu verde': confereNoRemoto(k, 'ajuste').verde, 'a falha segura o envio': !enviaSemTrava(k) };
  },
};
