<script lang="ts">
  import { reais as emReais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { alta, diaLongo } from '../nucleo/tempo';
  import { melhor } from './leitura';
  import type { Centavos, Dia } from '../nucleo/tipos';
  import { plural } from '../nucleo/texto';
  /** Quanto entrou em cada dia. Arrastar ou setas escolhem o dia, e o valor aparece em texto. A média é a do servidor, por dia aberto. */
  const { v, media: m, abertos, reais = emReais }: { v: { dia: Dia; entrou: Centavos }[]; media: Centavos; abertos: number; reais?: (v: Centavos) => string } = $props();
  const top = $derived(Math.max(1, m, melhor(v)?.entrou ?? 1));
  // svelte-ignore state_referenced_locally
  let i = $state(Math.max(0, v.findIndex((d) => d === melhor(v))));
  const c = $derived(v[Math.min(i, v.length - 1)]);
  const diz = $derived(c ? `${alta(diaLongo(c.dia))}: ${reais(c.entrou)}` : '');
  let puxa = false;
  function toca(e: PointerEvent): void {
    const r = (e.currentTarget as Element).getBoundingClientRect();
    i = Math.max(0, Math.min(v.length - 1, Math.floor(((e.clientX - r.x) / r.width) * v.length)));
  }
  function anda(e: KeyboardEvent): void {
    const d = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, Home: -99, End: 99 }[e.key];
    if (!d) return;
    e.preventDefault();
    i = Math.max(0, Math.min(v.length - 1, i + d));
  }
</script>

{#if c}
  <div class="linha larga cima"><p><b>{diz}</b> <small>{c === melhor(v) ? 'O melhor dia do mês.' : c.entrou >= m ? 'Acima da média.' : 'Abaixo da média.'}{abertos ? ` A média é ${reais(m)} por dia, ${abertos === 1 ? 'no único dia aberto' : `nos ${plural(abertos, 'dia aberto', 'dias abertos')}`}` : ''}</small></p><button class="bt" onclick={() => rota.vai(`/caixa?mes=${c.dia.slice(0, 7)}&dia=${c.dia}`)}>Ver o dia</button></div>
  <div class="dias" role="slider" tabindex="0" aria-label="Dia" aria-valuemin={1} aria-valuemax={v.length} aria-valuenow={i + 1} aria-valuetext={diz} onkeydown={anda}
    onpointerdown={(e) => { puxa = true; e.currentTarget.setPointerCapture(e.pointerId); toca(e); }} onpointermove={(e) => puxa && toca(e)} onpointerup={() => (puxa = false)} onpointercancel={() => (puxa = false)}>
    <span class="media" style:--r={(abertos ? m : 0) / top}></span>
    {#each v as d, n (d.dia)}<span class={['dia', { vez: n === i }]} style:--i={Math.min(n, 20)}><i style:height="{(d.entrou / top) * 100}%"></i><small>{v.length > 16 && n % 2 && n !== i ? '' : Number(d.dia.slice(8))}</small></span>{/each}
  </div>
{/if}

<style>
  .cima {
    min-height: 42px;
  }
  p {
    line-height: 1.4;
  }
  b {
    font-weight: 600;
  }
  .cima .bt {
    white-space: nowrap;
  }
  .cima small {
    font-size: 13px;
    color: var(--tinta-2);
  }
  .dias {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 136px;
    padding-top: 8px;
    border-radius: var(--r);
    cursor: ew-resize;
    touch-action: pan-y;
    user-select: none;
  }
  .dia {
    flex: 1;
    min-width: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr) 18px;
    justify-items: center;
    gap: 4px;
  }
  .dia small {
    font-size: 11.5px;
    color: var(--tinta-3);
  }
  i {
    width: 66%;
    max-width: 30px;
    min-height: 3px;
    align-self: end;
    border-radius: 4px;
    background: color-mix(in srgb, var(--cor) 38%, var(--papel));
    transform-origin: bottom;
    animation: cresce 620ms var(--curva) calc(var(--i) * 18ms) backwards;
    transition: background-color 180ms;
  }
  .vez i {
    background: var(--cor);
  }
  .vez small {
    font-weight: 700;
    color: var(--tinta);
  }
  .media {
    position: absolute;
    left: 0;
    right: 0;
    bottom: calc(22px + (100% - 30px) * var(--r));
    border-top: 1.5px dashed var(--tinta-3);
  }
  @keyframes cresce {
    from {
      transform: scaleY(0);
    }
  }
</style>
