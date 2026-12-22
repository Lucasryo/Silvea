<script lang="ts">
  import type { Compromisso } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { agenda } from './estado.svelte';
  import { pedeConfirmacao } from './pede';

  /** Pedir a confirmação por mensagem. Fica marcado quem já recebeu, e dá para mandar de novo. */
  const { c, fone }: { c: Compromisso; fone: string } = $props();
  let mandou = $state(false);
  let indo = $state(false);
  async function manda(): Promise<void> {
    indo = true;
    mandou = (await pedeConfirmacao(c, fone, agenda.prof(c.profissional_id)?.curto ?? '')) || mandou;
    indo = false;
  }
</script>

<button class={['bt so', { solto: mandou }]} disabled={indo} title={mandou ? 'Mandar de novo' : 'Pedir por mensagem'} aria-label={mandou ? `Pedido mandado para ${c.paciente.nome}. Mandar de novo` : `Pedir confirmação de ${c.paciente.nome} por mensagem`} onclick={manda}><Icone nome={mandou ? 'certo' : 'mandar'} t={16} /></button>
