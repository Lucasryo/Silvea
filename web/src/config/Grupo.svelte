<script lang="ts">
  import type { Snippet } from 'svelte';
  import { tick } from 'svelte';
  import { rota } from '../nucleo/rota.svelte';
  /** Um assunto das configurações: o nome por fora, as linhas dentro. */
  const { titulo, sub = '', id, acao, children }: { titulo: string; sub?: string; id?: string; acao?: Snippet; children: Snippet } = $props();
  /** A busca trouxe até aqui: o assunto inteiro vem para a vista. */
  const chamado = $derived(Boolean(id) && rota.parametros.get('em') === id);
  let no = $state<HTMLElement>();
  $effect(() => {
    if (chamado) void tick().then(() => no?.scrollIntoView({ block: 'start' }));
  });
</script>

<section class={['bandeja', { chamado }]} {id} aria-label={titulo} bind:this={no}>
  <header><h2>{titulo}</h2>{#if sub}<small class="corta">{sub}</small>{/if}<span class="cresce"></span>{@render acao?.()}</header>
  <div class="miolo linhas">{@render children()}</div>
</section>

<style>
  section {
    scroll-margin-top: 80px;
  }
  h2 {
    color: var(--tinta);
    flex: none;
    font-size: 13.5px;
    white-space: nowrap;
  }
  small {
    min-width: 0;
    font-size: 12.5px;
    font-weight: 400;
  }
  .linhas.miolo {
    padding: 0;
  }
  .chamado header {
    animation: acende 2200ms ease-out;
  }
  @keyframes acende {
    0%,
    55% {
      background: var(--suave);
    }
  }
  @media (max-width: 560px) {
    h2 {
      flex: 0 1 auto;
      white-space: normal;
    }
    small {
      display: none;
    }
  }
</style>
