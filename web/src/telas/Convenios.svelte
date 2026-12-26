<script lang="ts">
  import { rota } from '../nucleo/rota.svelte';

  /** `/convenios` é o caminho do dinheiro de todos. `/convenios/{id}` é um deles por inteiro. */
  const um = $derived(rota.pedacos[1] && rota.pedacos[1] !== 'negados' ? rota.pedacos[1] : null);
</script>

{#if um}{#await import('../convenios/Um.svelte') then { default: Um }}<Um id={um} />{/await}
{:else}{#await import('../convenios/Todos.svelte') then { default: Todos }}<Todos />{/await}{/if}
