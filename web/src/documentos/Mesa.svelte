<script lang="ts">
  import type { Snippet } from 'svelte';
  /** A folha à esquerda e o que se decide à direita: escolher o modelo e preencher acontecem no mesmo lugar. */
  const { folha, lado, soLado = false }: { folha: Snippet; lado: Snippet; /** Em tela estreita, a folha só aparece depois de escolhida. */ soLado?: boolean } = $props();
</script>

<div class="pagina mesa sem-papel">
  <div class={['papelada', { some: soLado }]}>{@render folha()}</div>
  <aside class="pilha">{@render lado()}</aside>
</div>

<style>
  .mesa {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 32px;
    align-items: start;
  }
  .papelada {
    container-type: inline-size;
    padding: 28px;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  aside {
    position: sticky;
    top: 20px;
  }
  @media (max-width: 1000px) {
    .mesa {
      grid-template-columns: minmax(0, 1fr);
      gap: 20px;
    }
    aside {
      position: static;
      order: -1;
    }
    .some {
      display: none;
    }
  }
  @media (max-width: 760px) {
    .papelada {
      padding: 0;
      background: none;
    }
  }
</style>
