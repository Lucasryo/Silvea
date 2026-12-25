<script lang="ts">
  import { tracos } from './texto';
  /** A miniatura do modelo: dá para reconhecer a folha antes de ler o nome. */
  const { texto }: { texto: string } = $props();
</script>

<span class="folhinha sempre-claro" aria-hidden="true"><i class="topo"></i>{#each tracos(texto, 4) as l, k (k)}<span>{#each l as t, j (j)}<i class={t.tom} style:width="{t.w}%"></i>{/each}</span>{/each}</span>

<style>
  .folhinha {
    display: grid;
    align-content: start;
    gap: 4px;
    flex: none;
    width: 42px;
    height: 50px;
    padding: 6px;
    border: 1px solid var(--linha-forte);
    border-radius: 4px;
    background: var(--papel);
    overflow: hidden;
    transition: transform 280ms var(--curva), box-shadow 280ms;
  }
  :global(button:hover) > .folhinha {
    transform: translateY(-2px) rotate(-1.5deg);
    box-shadow: var(--sombra);
  }
  span span {
    display: flex;
    gap: 4%;
    min-height: 3px;
  }
  i {
    height: 3px;
    border-radius: 1px;
    background: var(--linha-forte);
  }
  .cor {
    background: var(--cor);
  }
  .ambar {
    background: color-mix(in srgb, var(--atencao) 55%, var(--papel));
  }
  .topo {
    width: 40%;
    margin-bottom: 2px;
    background: var(--cor);
  }
</style>
