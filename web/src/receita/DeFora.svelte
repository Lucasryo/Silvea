<script lang="ts">
  import { alta } from '../nucleo/tempo';
  import type { DeFora } from './ficou';

  /** O que o texto diz de remédio e a Silvea não pôs na receita, com o motivo. Se for para tomar, um toque põe. */
  interface Props { l: DeFora[]; onpoe?: ((x: DeFora) => void) | undefined }
  const { l, onpoe }: Props = $props();
</script>

{#if l.length}
  <details class="miudo fora">
    <summary>Do texto, fora da receita: {l.map((x) => `${x.itens.map((i) => i.nome).join(' e ') || `“${x.trecho}”`} (${x.diz})`).join(', ')}</summary>
    <ul>{#each l as x, n (n)}<li><p>“{x.trecho}” <b>{alta(x.diz)}</b></p>{#if onpoe}<button type="button" class="bt" onclick={() => onpoe(x)}>Pôr na receita</button>{/if}</li>{/each}</ul>
  </details>
{/if}

<style>
  .fora {
    overflow-wrap: anywhere;
  }
  summary {
    min-height: var(--alvo);
    align-content: center;
    cursor: pointer;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 14px;
    padding: 6px 0;
    border-top: 1px solid var(--linha);
  }
  p {
    flex: 1 1 220px;
    min-width: 0;
  }
  b {
    font-weight: 600;
  }
</style>
