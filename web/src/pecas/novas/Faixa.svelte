<script lang="ts">
  import type { Snippet } from 'svelte';
  /** A faixa de ferramentas logo abaixo do cabeçalho: filtro ou abas à esquerda, a ação principal à direita. */
  const { children }: { children: Snippet } = $props();
</script>

<div class="faixa sem-papel">{@render children()}</div>

<style>
  .faixa {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 54px;
    padding: 0 24px;
    border-bottom: 1px solid var(--linha);
  }
  .faixa > :global(.bt) {
    flex: none;
  }
  /* O voltar que abre a faixa começa na margem da página, não no respiro do botão. */
  .faixa > :global(.bt.solto:first-child:not(.so)) {
    margin-left: -14px;
  }
  .faixa > :global([role='tablist']) {
    flex: none;
  }
  /* A dica da busca cabe inteira. */
  .faixa > :global(.acha) {
    min-width: 168px;
    flex: 0 1 230px;
  }
  /* Aba, busca e botão não cabem lado a lado numa janela média: as abas ganham a própria linha antes das outras faixas. */
  @media (min-width: 901px) and (max-width: 1100px) {
    /* Só botões, e muitos: o último desce em vez de sair pela borda. */
    .faixa:not(:has(> :global(.acha))) {
      flex-wrap: wrap;
      padding-block: 8px;
    }
    .faixa:has(> :global([role='tablist'])):has(> :global(.acha), > :global(.bt ~ .bt)) {
      flex-wrap: wrap;
      padding-top: 8px;
    }
    .faixa:has(> :global(.acha), > :global(.bt ~ .bt)) > :global([role='tablist']) {
      order: 9;
      flex: 1 1 100%;
    }
  }
  @media (max-width: 900px) {
    .faixa {
      flex-wrap: wrap;
      padding: 8px 16px;
    }
    /* Com busca na faixa, ela ocupa o que sobra e o espaçador sai. */
    .faixa:has(> :global(.acha)) > :global(.cresce) {
      display: none;
    }
    .faixa > :global(.acha) {
      flex: 1 1 168px;
    }
    /* As abas descem para a própria linha e o traço delas encosta na borda da faixa. */
    .faixa > :global([role='tablist']) {
      order: 9;
      flex: 1 1 100%;
      margin: 0 -16px -8px;
      padding-inline: 6px;
    }
  }
  @media (max-width: 560px) {
    .faixa > :global(.cresce) {
      display: none;
    }
    .faixa > :global(.bt) {
      flex: 1 1 auto;
    }
    .faixa > :global(.bt.solto:first-child:not(.so)) {
      flex: none;
    }
  }
</style>
