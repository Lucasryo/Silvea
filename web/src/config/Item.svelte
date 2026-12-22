<script lang="ts">
  import type { Snippet } from 'svelte';
  import { tick } from 'svelte';
  import { rota } from '../nucleo/rota.svelte';
  import Icone from '../pecas/Icone.svelte';
  /** Uma linha de ajuste: o que é, o que muda e o valor de agora. Com `onabre`, a linha inteira é o botão. */
  interface Props { nome: string; diz?: string; id?: string; tom?: '' | 'atencao'; onabre?: ((e: MouseEvent) => void) | undefined; desligado?: boolean; children?: Snippet }
  const { nome, diz = '', id, tom = '', onabre, desligado = false, children }: Props = $props();
  /** A busca trouxe até aqui: a linha vem para a vista e acende. */
  const chamado = $derived(Boolean(id) && rota.parametros.get('em') === id);
  let no = $state<HTMLElement>();
  $effect(() => {
    if (chamado) void tick().then(() => no?.scrollIntoView({ block: 'center' }));
  });
</script>

{#snippet dentro()}<span class="cresce"><b>{nome}</b>{#if diz}<small class={tom}>{diz}</small>{/if}</span>{@render children?.()}{/snippet}

{#if onabre}<button bind:this={no} class={['item', { chamado }]} disabled={desligado} onclick={onabre}>{@render dentro()}<Icone nome="dir" t={16} /></button>
{:else}<div bind:this={no} class={['item', { chamado }]}>{@render dentro()}</div>{/if}

<style>
  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 52px;
    padding: 8px 14px;
    text-align: left;
    transition: background-color 120ms;
  }
  :global(.item) + .item {
    border-top: 1px solid var(--linha);
  }
  button.item:hover:not(:disabled) {
    background: var(--nevoa);
  }
  button.item:focus-visible {
    outline-offset: -2px;
  }
  .item > :global(svg) {
    color: var(--tinta-3);
  }
  b {
    display: block;
    font-weight: 550;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.4;
  }
  .atencao {
    color: var(--atencao);
  }
  @media (max-width: 560px) {
    div.item {
      flex-wrap: wrap;
    }
    .cresce {
      flex: 1 1 190px;
    }
  }
  .chamado {
    animation: acende 2200ms ease-out;
  }
  @keyframes acende {
    0%,
    55% {
      background: var(--suave);
    }
  }
</style>
