<script lang="ts">
  import type { Snippet } from 'svelte';
  import { fade } from 'svelte/transition';
  import { sessao } from '../nucleo/sessao.svelte';
  import { CORES } from '../pecas/capas/capas';
  import { fotoDe, lugarDe } from './fundo';
  import { jeito } from './jeito.svelte';

  /** O lugar da conversa: um painel de cantos redondos com uma foto da natureza atrás, que se apaga quando há o que ler. */
  const { calmo, children }: { calmo: boolean; children: Snippet } = $props();
  const lugar = $derived(jeito.carregou ? lugarDe(jeito.v.fundo, sessao.minuto) : null);
  const quieto = matchMedia('(prefers-reduced-motion: reduce)').matches;
</script>

<div class={['palco', { calmo, liso: !lugar }]}>
  {#key lugar}{#if lugar}<div class="foto" aria-hidden="true" transition:fade={{ duration: quieto ? 0 : 700 }} style:background-color={CORES[lugar]} style:background-image="url({fotoDe(lugar)})"></div>{/if}{/key}
  <div class="veu" aria-hidden="true"></div>
  {@render children()}
</div>

<style>
  .palco {
    --fora: 10px;
    position: relative;
    isolation: isolate;
    display: flex;
    height: calc(100dvh - 60px - 2 * var(--fora));
    margin: var(--fora);
    overflow: hidden;
    border-radius: 28px;
    background: var(--nevoa);
    box-shadow: inset 0 0 0 1px var(--linha);
  }
  .foto,
  .veu {
    position: absolute;
    inset: 0;
    z-index: -1;
    pointer-events: none;
  }
  .foto {
    background-position: 50% 62%;
    background-size: cover;
    animation: assenta 1600ms var(--curva);
  }
  @keyframes assenta {
    from {
      scale: 1.05;
    }
  }
  /* Quem se lê fica sobre o claro; a foto aparece inteira nas bordas. */
  .veu {
    background: radial-gradient(ellipse 62% 58% at 50% 44%, color-mix(in srgb, var(--papel) 82%, transparent), color-mix(in srgb, var(--papel) 60%, transparent) 55%, color-mix(in srgb, var(--papel) 8%, transparent));
  }
  .veu::after {
    position: absolute;
    inset: 0;
    background: var(--papel);
    opacity: 0;
    transition: opacity 420ms var(--curva);
    content: '';
  }
  .calmo .veu::after {
    opacity: 0.8;
  }
  .liso .veu {
    display: none;
  }
  @media screen {
    :global(:root[data-escura]) .foto {
      filter: brightness(0.5) saturate(0.85);
    }
  }
  @media (max-width: 900px) {
    .palco {
      --fora: 8px;
      --barra: calc(51px + env(safe-area-inset-bottom));
      height: calc(100dvh - 60px - var(--barra) - 2 * var(--fora));
      border-radius: 22px;
    }
    .veu {
      background: color-mix(in srgb, var(--papel) 62%, transparent);
    }
  }
  /* Com o teclado aberto a barra de baixo some, e o painel desce para o lugar dela. */
  @media (max-width: 900px) and (max-height: 600px) {
    :global(body:has(textarea:focus, input:focus:not([type='checkbox'], [type='radio'], [type='range']))) .palco {
      --barra: 0px;
    }
  }
</style>
