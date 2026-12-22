<script lang="ts">
  /** Uma linha miúda de barras, para comparar a forma sem ler número. A última é o agora. */
  const { v, nome, tom = '', alto = 26, largo = 96 }: { v: number[]; nome: string; tom?: '' | 'mal'; alto?: number; largo?: number } = $props();
  const topo = $derived(Math.max(1, ...v));
</script>

<svg class={tom} width={largo} height={alto} viewBox="0 0 {v.length} 100" preserveAspectRatio="none" role="img" aria-label={nome}>
  {#each v as n, i (i)}<rect class={{ vazio: !n, agora: i === v.length - 1 }} x={i + 0.12} y={n ? 100 - Math.max(10, (n / topo) * 100) : 96} width="0.76" height={n ? Math.max(10, (n / topo) * 100) : 4} />{/each}
</svg>

<style>
  svg {
    display: inline-block;
    vertical-align: middle;
  }
  rect {
    fill: #a9aaad;
  }
  .agora {
    fill: var(--cor);
  }
  .mal rect {
    fill: var(--critico);
  }
  rect.vazio.vazio {
    fill: var(--linha-forte);
  }
</style>
