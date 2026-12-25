<script lang="ts">
  import { diferenca, escreve } from '../numero';
  import type { Linha } from '../tipos';
  /** Uma medida no tempo, na largura do lado: a linha, o valor de agora e quanto mudou desde o começo. */
  const { s, casas, alto = 46 }: { s: Linha; casas: number; alto?: number } = $props();
  const v = $derived(s.pontos.map((p) => p.v));
  const a = $derived(Math.min(...v)), b = $derived(Math.max(...v));
  const t0 = $derived(Date.parse(s.pontos[0]!.em)), t1 = $derived(Date.parse(s.pontos.at(-1)!.em));
  const x = (q: string): number => (t1 === t0 ? 50 : 2 + ((Date.parse(q) - t0) / (t1 - t0)) * 95);
  const y = (n: number): number => (a === b ? 50 : 84 - ((n - a) / (b - a)) * 68);
  const dif = $derived(v.length > 1 ? diferenca(v.at(-1)!, v[0]!, casas) || 'igual' : '');
</script>

<div class="curva">
  <span class="n"><b>{s.nome}</b><small>{dif ? `${dif} no período` : 'uma vez'}</small></span>
  <span class="r" style:height="{alto}px" role="img" aria-label="{s.nome}: {s.pontos.map((p) => escreve(p.v, casas)).join(', ')} {s.unidade ?? ''}">
    <svg viewBox="0 0 100 100" preserveAspectRatio="none"><polyline points={s.pontos.map((p) => `${x(p.em)},${y(p.v)}`).join(' ')} /></svg>
    <i style:left="{x(s.pontos.at(-1)!.em)}%" style:top="{y(v.at(-1)!)}%"></i>
  </span>
  <span class="v"><b>{escreve(v.at(-1), casas)}</b>{#if s.unidade}<small>{s.unidade}</small>{/if}</span>
</div>

<style>
  .curva {
    display: grid;
    grid-template-columns: 112px minmax(0, 1fr) auto;
    gap: 14px;
    align-items: center;
    padding: 5px 0;
    border-top: 1px solid var(--linha);
  }
  .n b,
  .n small {
    display: block;
  }
  .n b {
    font-weight: 550;
  }
  small {
    color: var(--tinta-3);
    font-size: 12px;
  }
  .r {
    position: relative;
  }
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  polyline {
    fill: none;
    stroke: var(--tinta-3);
    stroke-width: 1.5;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }
  i {
    position: absolute;
    width: 10px;
    height: 10px;
    margin: -5px;
    border: 2px solid var(--papel);
    border-radius: 50%;
    background: var(--cor);
  }
  .v {
    min-width: 62px;
    text-align: right;
  }
  .v b {
    font-size: 16px;
    font-weight: 600;
  }
  .v small {
    margin-left: 3px;
  }
</style>
