<script lang="ts">
  import { liga } from '../../nucleo/rota.svelte';
  import Rosto from '../Rosto.svelte';
  /** O nome na linha da tabela: rosto quando é gente, uma linha de apoio embaixo, e o toque que abre. */
  interface Props { nome: string; sub?: string; rosto?: string; vivo?: boolean; fraco?: boolean; href?: string; onabre?: (e: MouseEvent) => void }
  const { nome, sub = '', rosto, vivo = false, fraco = false, href, onabre }: Props = $props();
</script>

{#snippet dentro()}{#if rosto}<Rosto nome={rosto} t={30} {vivo} />{/if}<span><b>{nome}</b>{#if sub}<small>{sub}</small>{/if}</span>{/snippet}
{#if href}<a class={['quem', { fraco }]} {href} {@attach liga} onclick={onabre}>{@render dentro()}</a>
{:else}<button class={['quem', { fraco }]} onclick={onabre}>{@render dentro()}</button>{/if}

<style>
  .quem {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    border-radius: 6px;
    text-align: left;
  }
  @media (pointer: coarse) {
    .quem {
      padding-block: 5px;
      margin-block: -5px;
    }
  }
  span {
    min-width: 0;
  }
  b,
  small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    line-height: 1.35;
  }
  b {
    font-weight: 600;
  }
  .fraco b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  small {
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
