<script lang="ts">
  import type { Snippet } from 'svelte';
  /** Palavra da frase que se toca para mudar. Corre junto com o texto, coisa que um botão comum não faz. */
  const { nome, fraco = false, onabre, children }: { nome?: string; fraco?: boolean; onabre: (e: Event) => void; children: Snippet } = $props();
</script>

<span class={['trecho', { fraco }]} role="button" tabindex="0" aria-label={nome} onclick={onabre} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); onabre(e); } }}>{@render children()}</span>

<style>
  span {
    cursor: pointer;
    box-decoration-break: clone;
  }
  .fraco {
    color: var(--tinta-2);
  }
</style>
