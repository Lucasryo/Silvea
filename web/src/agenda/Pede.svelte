<script lang="ts">
  import { onMount } from 'svelte';
  import { horaDe, partes } from '../nucleo/tempo';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Compromisso } from '../nucleo/tipos';
  import { confirmacoes, falaPedido } from './confirmacoes.svelte';
  import { agenda } from './estado.svelte';
  import { pedeConfirmacao } from './pede';

  /** Pedir a confirmação por mensagem. O pedido fica guardado: a colega vê quem pediu e a que horas, e dá para mandar de novo. */
  const { c, fone }: { c: Pick<Compromisso, 'id' | 'paciente' | 'inicio' | 'profissional_id'>; fone: string } = $props();
  onMount(() => {
    const { dia } = partes(c.inicio, sessao.fuso);
    return confirmacoes.mostra(sessao.hoje < dia ? sessao.hoje : dia, dia);
  });
  const f = $derived(confirmacoes.de(c.id));
  let indo = $state(false);
  async function manda(): Promise<void> {
    indo = true;
    await pedeConfirmacao(c, fone, agenda.prof(c.profissional_id)?.curto ?? '');
    indo = false;
  }
</script>

{#if f && !f.aceita_mensagem}<small class="nao">Só por telefone</small>
{:else}<button class={['bt', { solto: f?.ultimo }]} disabled={indo} title={f?.ultimo ? `${falaPedido(f.ultimo)}. Mandar de novo` : undefined} aria-label={f?.ultimo ? `${falaPedido(f.ultimo)}. Mandar de novo para ${c.paciente.nome}` : `Pedir confirmação de ${c.paciente.nome} por mensagem`} onclick={manda}>{f?.ultimo ? `Pedido ${horaDe(f.ultimo.quando, sessao.fuso)}` : 'Pedir'}</button>{/if}

<style>
  .nao {
    flex: none;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .bt {
    flex: none;
    padding-inline: 12px;
    font-size: 13px;
  }
</style>
