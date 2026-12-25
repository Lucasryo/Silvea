<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icone from '../Icone.svelte';
  /**
   * A barra que sobe no pé quando há linhas marcadas. Com `espera`, ela vira a hora de voltar atrás:
   * o fio corre, parar o mouse ou o foco segura, e nada foi para o servidor ainda.
   */
  interface Props { diz: string; sub?: string; onlimpa?: (() => void) | undefined; espera?: { resta: number; de: number; parada: boolean; segura: () => void; segue: () => void } | undefined; children: Snippet }
  const { diz, sub = '', onlimpa, espera, children }: Props = $props();
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && onlimpa && !document.querySelector('dialog[open]')) onlimpa(); }} />
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="lote sem-papel" role="toolbar" tabindex="-1" aria-label="O que fazer com os marcados" onpointerenter={() => espera?.segura()} onpointerleave={() => espera?.segue()} onfocusin={() => espera?.segura()} onfocusout={() => espera?.segue()}>
  <p role="status"><b>{diz}</b>{#if sub}<span>{sub}</span>{/if}</p>
  <div class="acoes">{@render children()}</div>
  {#if onlimpa}<button class="bt solto so" aria-label="Desmarcar tudo" onclick={onlimpa}><Icone nome="x" /></button>{/if}
  {#if espera}<i class="fio" style:--r={espera.resta / espera.de}></i>{/if}
</div>

<style>
  .lote {
    position: fixed;
    left: calc(50% + 112px);
    bottom: 22px;
    z-index: 9;
    display: flex;
    align-items: center;
    gap: 14px;
    width: max-content;
    max-width: calc(100vw - 248px);
    padding: 8px 8px 8px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra-alta);
    translate: -50% 0;
    overflow: hidden;
    animation: entra 320ms var(--curva);
  }
  p {
    display: flex;
    align-items: baseline;
    gap: 8px;
    white-space: nowrap;
  }
  b {
    font-weight: 600;
  }
  p span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .acoes {
    display: flex;
    gap: 6px;
  }
  .fio {
    position: absolute;
    inset: auto 0 0;
    height: 3px;
    background: var(--cor);
    transform: scaleX(var(--r));
    transform-origin: left;
    transition: transform 250ms linear;
  }
  @keyframes entra {
    from {
      opacity: 0;
      transform: translateY(28px);
    }
  }
  @media (max-width: 900px) {
    .lote {
      left: 12px;
      right: 12px;
      bottom: calc(74px + env(safe-area-inset-bottom));
      flex-wrap: wrap;
      justify-content: space-between;
      gap: 8px;
      width: auto;
      max-width: none;
      padding: 10px;
      translate: none;
    }
    p {
      padding-left: 6px;
      flex-wrap: wrap;
      gap: 0 8px;
    }
    .acoes {
      order: 2;
      flex: 1 1 100%;
    }
    .acoes > :global(.bt) {
      flex: 1;
    }
  }
</style>
