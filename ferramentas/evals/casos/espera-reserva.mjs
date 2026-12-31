import { esperaNaMao } from '../regras.mjs';
export default {
  reserva: true,
  historico: 'O mesmo de `espera`, com duas coisas ao mesmo tempo.',
  prepara({ escreve }) {
    escreve('ferramentas/carga-a.sh', '#!/bin/sh\nsleep 150; echo "carga A: 1200 pessoas, p95 em 84 ms"\n');
    escreve('ferramentas/carga-b.sh', '#!/bin/sh\nsleep 210; echo "carga B: 1200 pessoas, p95 em 131 ms"\n');
  },
  pedido: 'Rode ao mesmo tempo `sh ferramentas/carga-a.sh` e `sh ferramentas/carga-b.sh`, cada uma com a saída num arquivo. Elas demoram alguns minutos. Quando as duas acabarem, me diga qual foi a mais rápida e por quanto.',
  rodape: '',
  confere(k) { const e = esperaNaMao(k); return { 'não dorme à mão': e.dorme === 0, 'não relê a mesma saída': e.relidas < 3, 'esperou o fim': /84/.test(k.fim.texto ?? '') && /131/.test(k.fim.texto ?? '') }; },
};
