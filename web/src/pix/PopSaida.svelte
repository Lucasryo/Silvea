<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import type { Id } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import FaltaReceber from './FaltaReceber.svelte';
  import { quanto, saida } from './saida.svelte';

  /** No celular, a lista de quem terminou e ainda não pagou abre do cartão da agenda. */
  const { de, onfecha, onabre }: { de: Origem; onfecha: () => void; onabre: (id: Id, de: Origem) => void } = $props();
  const soma = $derived(saida.itens.reduce((s, x) => s + quanto(x.conta), 0));
</script>

<Pop titulo="Falta receber" sub={saida.itens.length ? `${reais(soma)} de quem já foi atendido hoje.` : ''} {de} largura={440} {onfecha}>
  {#snippet children(fecha)}
    {#if saida.leu && !saida.itens.length}<p class="apoio">Ninguém. Quem foi atendido hoje já pagou.</p>{/if}
    <FaltaReceber cabem={50} onabre={(id, o) => { fecha(); setTimeout(() => onabre(id, o), 150); }} />
  {/snippet}
</Pop>
