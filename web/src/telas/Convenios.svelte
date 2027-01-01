<script lang="ts">
  import { veConta } from '../convenios/guia';
  import { rota } from '../nucleo/rota.svelte';

  /**
   * `/convenios` é o caminho do dinheiro de todos, `/convenios/guias` o que falta digitar no portal e `/convenios/{id}` um
   * deles por inteiro. Quem só recebe no balcão prepara as guias, e não vê a conta.
   */
  const um = $derived(rota.pedacos[1] && !['negados', 'guias'].includes(rota.pedacos[1]) ? rota.pedacos[1] : null);
</script>

{#if !veConta()}<h1 class="so-leitor">Convênios, guias para digitar</h1><div class="pagina">{#await import('../convenios/Guias.svelte') then { default: Guias }}<Guias />{/await}</div>
{:else if um}{#await import('../convenios/Um.svelte') then { default: Um }}<Um id={um} />{/await}
{:else}{#await import('../convenios/Todos.svelte') then { default: Todos }}<Todos />{/await}{/if}
