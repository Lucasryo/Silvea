<script lang="ts">
  import type { Snippet } from 'svelte';
  import { rota } from '../nucleo/rota.svelte';
  import Icone from '../pecas/Icone.svelte';

  /** O topo das telas que moram em Configurações: sempre com o caminho de volta. */
  const { titulo, sub = '', children }: { titulo: string; sub?: string; children?: Snippet } = $props();
</script>

<header>
  <div><button class="volta" onclick={() => rota.vai('/configuracoes')}><Icone nome="esq" t={16} />Configurações</button>
    <h1>{titulo}</h1>{#if sub}<p class="apoio">{sub}</p>{/if}</div>
  {#if children}<div class="linha quebra">{@render children()}</div>{/if}
</header>

<style>
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 24px;
  }
  .volta {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-height: var(--alvo);
    margin: -14px 0 -4px -4px;
    padding: 0 8px 0 0;
    color: var(--link);
    font-size: 13px;
    font-weight: 500;
  }
  .volta:hover {
    text-decoration: underline;
  }
</style>
