<script lang="ts">
  import Icone from '../pecas/Icone.svelte';
  import { dia } from './dia.svelte';
</script>

<div class="casa" role="status" aria-live="polite">
  {#if dia.aviso}
    {#key dia.aviso.n}
      {const a = $derived(dia.aviso)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="faixa" onpointerenter={() => dia.segura()} onpointerleave={() => dia.segue()}>
        <span>{a.texto}</span>
        {#if a.de !== null}<button class="volta" onclick={() => dia.desfaz(a.de!)}>Desfazer</button>{/if}
        <button class="fecha" aria-label="Fechar recado" onclick={() => (dia.aviso = null)}><Icone nome="x" t={16} /></button>
      </div>
    {/key}
  {/if}
</div>

<style>
  .casa {
    position: fixed;
    inset: auto 0 calc(20px + env(safe-area-inset-bottom));
    z-index: 40;
    display: grid;
    place-items: center;
    pointer-events: none;
  }
  .faixa {
    display: flex;
    align-items: center;
    max-width: calc(100vw - 24px);
    min-height: 44px;
    padding: 4px 4px 4px 18px;
    border: 1px solid rgb(255 255 255 / 0.14);
    border-radius: var(--r-g);
    background: var(--tinta);
    color: #fff;
    font-weight: 500;
    box-shadow: var(--sombra-alta);
    pointer-events: auto;
    animation: chega 320ms var(--curva);
  }
  span {
    margin-right: 6px;
  }
  .volta {
    min-height: var(--alvo);
    padding: 0 12px;
    border-radius: var(--r);
    color: var(--ambar);
    font-weight: 600;
  }
  .fecha {
    display: grid;
    place-items: center;
    width: var(--alvo);
    height: var(--alvo);
    border-radius: var(--r);
    color: #b9c6bf;
  }
  button:hover {
    background: rgb(255 255 255 / 0.1);
  }
  button:focus-visible {
    outline-color: #fff;
  }
  @keyframes chega {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
  }
</style>
