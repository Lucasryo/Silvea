<script lang="ts">
  import Icone from '../Icone.svelte';
  /** O que já fizeram com isto, e o botão de voltar em cada passo. Só busca quando alguém pede para ver. */
  const { alvo, vazio, titulo = 'O que aconteceu' }: { alvo: string; vazio?: string; titulo?: string } = $props();
  let ve = $state(false);
</script>

<section>
  <button class="abre" aria-expanded={ve} onclick={() => (ve = !ve)}><Icone nome="historia" t={17} /><span class="cresce">{titulo}</span><Icone nome="baixo" t={16} /></button>
  {#if ve}{#await import('../../desfazer/Historia.svelte') then { default: Historia }}<div class="surge"><Historia filtro="alvo_id={alvo}" {...vazio && { vazio }} /></div>{/await}{/if}
</section>

<style>
  section {
    margin-top: 16px;
    border-top: 1px solid var(--linha);
  }
  .abre {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    min-height: var(--alvo-g);
    font-weight: 600;
    text-align: left;
  }
  .abre > :global(svg:last-child) {
    color: var(--tinta-3);
    transition: transform 220ms var(--curva);
  }
  .abre[aria-expanded='true'] > :global(svg:last-child) {
    transform: rotate(180deg);
  }
</style>
