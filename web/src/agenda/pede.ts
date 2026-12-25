import { zap } from '../comercial/regra';
import { pede, recado } from '../nucleo/api';
import { noAppDoIphone } from '../nucleo/aparelho';
import { avisos } from '../nucleo/avisos.svelte';
import { sessao } from '../nucleo/sessao.svelte';
import type { Compromisso } from '../nucleo/tipos';
import { pedido } from './vaga';

/** Abre a conversa com a mensagem escrita. Quem manda é a pessoa: o sistema não envia nada sozinho. */
export async function pedeConfirmacao(c: Compromisso, telefone: string, curto: string): Promise<boolean> {
  // A janela nasce no toque: aberta depois da resposta, o navegador a barra.
  // No aplicativo do iPhone a janela vazia ficaria por cima: lá a conversa abre direto.
  const j = noAppDoIphone() ? null : open('', '_blank');
  try {
    const { url } = await pede<{ url: string }>('POST', '/links', { assunto: 'preconsulta', assunto_id: c.id });
    const vai = zap(telefone.replace(/\D/g, ''), pedido(c, curto, sessao.clinica?.nome ?? 'clínica', url, sessao.hoje, sessao.fuso, c.por_video && sessao.tem('telemedicina')));
    if (j) {
      j.opener = null;
      j.location.href = vai;
    } else location.href = vai;
    return true;
  } catch (e) {
    j?.close();
    avisos.ruim(recado(e));
    return false;
  }
}
