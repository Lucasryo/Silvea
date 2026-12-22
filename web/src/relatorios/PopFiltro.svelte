<script lang="ts">
  import type { Origem } from '../pecas/lugar';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import Pop from '../pecas/Pop.svelte';
  /** Quais nomes de uma coluna ficam na tabela. Muda na hora, com a janela aberta. */
  interface Props { nome: string; opcoes: { v: string; n: number }[]; sim: string[]; de: Origem; onmuda: (v: string[]) => void; onfecha: () => void }
  const { nome, opcoes, sim, de, onmuda, onfecha }: Props = $props();
  const vira = (v: string): void => onmuda(sim.includes(v) ? sim.filter((x) => x !== v) : [...sim, v]);
</script>

<Pop titulo={nome} largura={300} {de} {onfecha}>
  {#snippet children()}
    <ul>{#each opcoes as o (o.v)}<li><Caixinha nome={o.v} sim={sim.includes(o.v)} onmuda={() => vira(o.v)} /><button tabindex="-1" aria-hidden="true" onclick={() => vira(o.v)}><span class="corta">{o.v}</span><small>{o.n}</small></button></li>{/each}</ul>
  {/snippet}
  {#snippet pe(fecha)}<button class="bt" disabled={!sim.length} onclick={() => onmuda([])}>Mostrar todos</button><button class="bt" onclick={fecha}>Fechar</button>{/snippet}
</Pop>

<style>
  ul {
    margin: 0 -8px;
  }
  li {
    display: flex;
    align-items: center;
    padding-left: 8px;
    border-radius: var(--r);
  }
  li:hover {
    background: var(--nevoa);
  }
  button {
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-width: 0;
    min-height: var(--alvo);
    padding: 4px 8px 4px 10px;
  }
  small {
    color: var(--tinta-3);
    font-size: 12.5px;
  }
</style>
