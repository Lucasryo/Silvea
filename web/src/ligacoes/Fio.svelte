<script lang="ts">
  import type { EstadoLigacao } from './tipos';
  /** O fio entre a clínica e o que está do outro lado. Inteiro passa a gota; com problema, parte no meio; desligado é só o traço. */
  const { estado }: { estado: EstadoLigacao } = $props();
</script>

<svg class={estado} viewBox="0 0 64 20" width="64" height="20" aria-hidden="true">
  {#if estado === 'com_problema'}<path d="M9 10H25M39 10H55" /><path class="falha" d="M28 5l8 10M36 5l-8 10" />
  {:else}<path d="M9 10H55" />{/if}
  <circle cx="6" cy="10" r="3.5" /><circle cx="58" cy="10" r="3.5" />
  {#if estado === 'ligada'}<circle class="gota" cx="6" cy="10" r="3.5" />{/if}
</svg>

<style>
  svg {
    flex: none;
    overflow: visible;
  }
  path {
    fill: none;
    stroke: var(--linha-forte);
    stroke-width: 1.5;
  }
  circle {
    fill: var(--papel);
    stroke: var(--linha-forte);
    stroke-width: 1.5;
  }
  .ligada path,
  .ligada circle:not(.gota),
  .com_problema circle {
    stroke: var(--tinta-2);
  }
  .desligada path,
  .espera_contrato path {
    stroke-dasharray: 2 4;
  }
  .falha {
    stroke: var(--atencao);
    stroke-width: 1.8;
  }
  .gota {
    fill: var(--cor);
    stroke: none;
    transform: translateX(52px);
    animation: passa 1.1s var(--curva, cubic-bezier(0.22, 1, 0.36, 1)) var(--d, 0ms) backwards;
  }
  :global(:is(a, button):hover) > svg .gota {
    animation-name: passa-de-novo;
    animation-delay: 0ms;
  }
  @keyframes passa {
    from {
      transform: none;
    }
  }
  @keyframes passa-de-novo {
    from {
      transform: none;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .gota {
      animation: none !important;
    }
  }
</style>
