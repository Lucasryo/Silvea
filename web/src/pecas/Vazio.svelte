<script lang="ts">
  import type { Snippet } from 'svelte';
  import Gota from './Gota.svelte';
  const { titulo, texto = '', children }: { titulo: string; texto?: string; children?: Snippet } = $props();
</script>

<div class="vazio sobe">
  <Gota t={40} />
  <h2>{titulo}</h2>
  {#if texto}<p class="apoio">{texto}</p>{/if}
  {@render children?.()}
</div>

<style>
  .vazio {
    display: grid;
    justify-items: center;
    gap: 10px;
    max-width: 420px;
    margin: 14vh auto 0;
    padding: 0 16px;
    text-align: center;
  }
</style>
