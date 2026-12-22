<script lang="ts">
  import type { Snippet } from 'svelte';
  /** Um assunto das configurações: o nome por fora, as linhas dentro. */
  const { titulo, sub = '', id, acao, children }: { titulo: string; sub?: string; id?: string; acao?: Snippet; children: Snippet } = $props();
</script>

<section class="bandeja" {id} aria-label={titulo}>
  <header><h2>{titulo}</h2>{#if sub}<small class="corta">{sub}</small>{/if}<span class="cresce"></span>{@render acao?.()}</header>
  <div class="miolo linhas">{@render children()}</div>
</section>

<style>
  section {
    scroll-margin-top: 80px;
  }
  h2 {
    color: var(--tinta);
    font-size: 13.5px;
    white-space: nowrap;
  }
  small {
    font-size: 12.5px;
    font-weight: 400;
  }
  .linhas.miolo {
    padding: 0;
  }
  @media (max-width: 560px) {
    small {
      display: none;
    }
  }
</style>
