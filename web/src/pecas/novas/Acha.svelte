<script lang="ts">
  import Icone from '../Icone.svelte';
  /** Procurar dentro da lista que está na tela. */
  let { valor = $bindable(''), nome, dica = 'Procurar' }: { valor?: string; nome: string; dica?: string } = $props();
</script>

<label class="acha"><Icone nome="busca" /><input class="entrada" type="search" placeholder={dica} aria-label={nome} bind:value={valor} onkeydown={(e) => { if (e.key === 'Escape' && valor) { e.stopPropagation(); valor = ''; } }} /></label>

<style>
  .acha {
    position: relative;
    display: block;
    width: 230px;
    flex: 0 1 auto;
    /* Cabe a dica inteira. Ao lado de muitos botões, quem cede é a linha, não a palavra. */
    min-width: 168px;
  }
  .acha > :global(svg) {
    position: absolute;
    left: 10px;
    top: 50%;
    translate: 0 -50%;
    color: var(--tinta-3);
    pointer-events: none;
  }
  .entrada {
    min-height: var(--alvo);
    padding: 4px 8px 4px 33px;
  }
  .entrada::-webkit-search-cancel-button {
    filter: grayscale(1) opacity(0.5);
  }
  @media (max-width: 620px) {
    .acha {
      width: 100%;
      flex: 1 1 160px;
    }
  }
</style>
