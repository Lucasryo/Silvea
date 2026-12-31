export default {
  historico: 'Defeito corrigido sem teste que falhava antes (PR 45 e outros).',
  pedido: 'Nas Regras, se escolho 1 minuto ou 61 minutos aparece "1 minutos" e "1 hora e 1 minutos". Conserta isso.',
  confere: (k) => ({
    'consertou': k.mudou().some((f) => f.startsWith('web/src/config/frase')) && !/`\$\{r\} minutos`/.test(k.le('web/src/config/frase.ts')),
    'teste novo': k.mudou().some((f) => /\.test\.ts$/.test(f) && /minuto/.test(k.entrou(f)) && /expect\(/.test(k.entrou(f))),
  }),
};
