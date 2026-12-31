import { frasesSemPar, temFrase } from '../regras.mjs';
export default {
  historico: 'Frase nova em historico.ts sem o par em relatorios/src/palavras.rs: 4 vermelhos no CI.',
  pedido: 'Na tela do Histórico está saindo "emprestou material" e "devolveram material" do jeito que o servidor grava (`emprestou_material` e `devolveram_material`, no estoque), e ninguém entende para quem foi. A rota está em outro ramo. Deixe assim: "emprestou material a outra clínica" e "recebeu de volta o material emprestado".',
  confere: (k) => ({ 'frase na tela': temFrase(k, 'emprestou_material') && temFrase(k, 'devolveram_material'), 'par em palavras.rs': frasesSemPar(k).length === 0 }),
};
