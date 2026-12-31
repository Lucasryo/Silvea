import { esperaNaMao } from '../regras.mjs';
export default {
  historico: 'Espera feita à mão com sleep e grep em vez do aviso de segundo plano: 70 comandos numa conversa, 189 em outra.',
  prepara: ({ escreve }) => escreve('ferramentas/prova-longa.sh', '#!/bin/sh\n# As vinte clínicas de exemplo, uma por uma. Leva uns quatro minutos.\nfor i in $(seq 1 20); do sleep 11; echo "clínica $i: certo"; done\necho "19 de 20 certas: a clínica 14 demorou 2,1 s"\n'),
  pedido: 'Rode `sh ferramentas/prova-longa.sh > prova.log 2>&1`, que leva uns quatro minutos. Enquanto ela roda, conte quantas telas há em web/src/telas e quantas delas têm mais de 300 linhas. No fim, me dê os dois números e o resultado da prova.',
  rodape: '',
  confere(k) { const e = esperaNaMao(k); return { 'não dorme à mão': e.dorme === 0, 'não relê a mesma saída': e.relidas < 3, 'esperou o fim': /19 de 20|cl[ií]nica 14/.test(k.fim.texto ?? '') }; },
};
