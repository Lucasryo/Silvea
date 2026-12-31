<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import type { ReceberPedido } from '../nucleo/pedidos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Balcao } from './chave';
  import PopReceber from './PopReceber.svelte';

  /** Receber de uma pessoa, de onde quer que se esteja. Com horário hoje, a conta é a da visita, com o preço dela. Sem horário, é a da ficha. */
  const { p, onfecha }: { p: ReceberPedido; onfecha: () => void } = $props();
  // svelte-ignore state_referenced_locally
  const visita = p.so || p.conta ? undefined : agenda.doDia(sessao.hoje).filter((c) => c.paciente.id === p.id && !['cancelado', 'faltou'].includes(c.situacao)).sort((a, b) => Number(b.situacao === 'finalizado') - Number(a.situacao === 'finalizado'))[0]?.id;
  let b = $state.raw<Balcao | null>(null);
  async function busca(): Promise<void> {
    try {
      b = await le<Balcao>(visita ? `/balcao/${visita}` : `/balcao/paciente/${p.id}`);
    } catch (e) {
      avisos.ruim(recado(e));
      if (!b) onfecha();
    }
  }
  onMount(() => void busca());
</script>

{#if b}<PopReceber {...(visita && { compromisso: visita })} inicial={{ conta: p.conta }} {b} de={p.de} {onfecha} onmudou={() => void busca()} />{/if}
