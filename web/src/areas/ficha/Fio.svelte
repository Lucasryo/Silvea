<script lang="ts">
  /** A linha de uma medida, pequena, do lado do número. O que se digita agora entra na ponta, em âmbar. */
  const { pontos, agora = null }: { pontos: { em: string; v: number }[]; agora?: number | null } = $props();
  const p = $derived.by(() => {
    const l = pontos.slice(-8);
    const t0 = Date.parse(l[0]?.em ?? ''), t1 = agora === null ? Date.parse(l.at(-1)?.em ?? '') : Date.now();
    const vs = [...l.map((x) => x.v), ...(agora === null ? [] : [agora])];
    const a = Math.min(...vs), b = Math.max(...vs);
    const y = (v: number): number => (a === b ? 12 : 21 - ((v - a) / (b - a)) * 18);
    const x = (q: number): number => (t1 === t0 ? 60 : 4 + ((q - t0) / (t1 - t0)) * 84);
    return { antes: l.map((q) => [x(Date.parse(q.em)), y(q.v)] as const), hoje: agora === null ? null : ([88, y(agora)] as const) };
  });
  const risco = (l: (readonly [number, number])[]): string => l.map((q) => q.map((n) => n.toFixed(1)).join(',')).join(' ');
</script>

{#if pontos.length + (agora === null ? 0 : 1) > 1}
  <svg viewBox="0 0 92 24" width="92" height="24" aria-hidden="true">
    <polyline points={risco(p.antes)} />
    {#if p.hoje && p.antes.length}<polyline class="novo" points={risco([p.antes.at(-1)!, p.hoje])} />{/if}
    {#each p.antes as q, i (i)}<circle cx={q[0]} cy={q[1]} r="1.6" />{/each}
    {#if p.hoje}<circle class="hoje" cx={p.hoje[0]} cy={p.hoje[1]} r="3.2" />{/if}
  </svg>
{/if}

<style>
  polyline {
    fill: none;
    stroke: var(--linha-forte);
    stroke-width: 1.5;
    stroke-linejoin: round;
  }
  circle {
    fill: var(--tinta-3);
  }
  .novo {
    stroke: var(--cor);
    stroke-width: 2;
  }
  .hoje {
    fill: var(--cor);
    transition: cy 280ms var(--curva);
  }
</style>
