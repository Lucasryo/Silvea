<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import type { Compromisso } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import FaltaReceber from '../pix/FaltaReceber.svelte';
  import { saida } from '../pix/saida.svelte';

  /** Quem foi atendido hoje e ainda não pagou. Sem ninguém assim, o cartão não aparece. */
  const { onabre }: { onabre: (c: Compromisso, de: Origem) => void } = $props();
  $effect(() => saida.liga());
</script>

{#if saida.itens.length || saida.recebendo}
  <section class="bandeja sobe" aria-labelledby="t-saiu">
    <header><h2 id="t-saiu">Falta receber</h2></header>
    <div class="miolo"><FaltaReceber onabre={(id, o) => { const c = agenda.comps.get(id); if (c) onabre(c, o); }} /></div>
  </section>
{/if}

<style>
  h2 {
    font-size: 13px;
    font-weight: 500;
    letter-spacing: 0;
  }
  .miolo {
    padding: 4px 8px 4px 12px;
  }
</style>
