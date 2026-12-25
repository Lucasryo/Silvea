<script lang="ts">
  import type { ItemReceita } from '../nucleo/tipos';
  import { diaDela } from './leitura';

  /** O dia da pessoa como um canal: cada hora com remédio é uma parada. Tocar mostra o que é. */
  const { itens, hoje, nome }: { itens: ItemReceita[]; hoje: string; nome: string } = $props();
  const dia = $derived(diaDela(itens, hoje));
  let vez = $state(0);
  const h = $derived(dia.horas[Math.min(vez, dia.horas.length - 1)]);
</script>

{#if dia.horas.length}
  <section class="cartao" aria-label="O dia de {nome} com esta receita">
    <h3>O dia de {nome} com esta receita</h3>
    <div class="canal">
      <i style:--ate={dia.horas.at(-1)!.h / 24}></i>
      {#each dia.horas as x, i (x.h)}
        <button style:left="{(x.h / 24) * 100}%" class={['sobe', { sim: x === h }]} style:--i={i} aria-pressed={x === h} aria-label="{x.h} horas: {x.toma.join(', ')}" onpointerenter={() => (vez = i)} onfocus={() => (vez = i)} onclick={() => (vez = i)}><b></b>{x.h === 24 ? '0' : x.h}h</button>
      {/each}
    </div>
    {#key h?.h}<p class="surge apoio">{h?.toma.join('. ')}</p>{/key}
  </section>
{/if}

<style>
  section {
    padding: 16px 20px 14px;
  }
  .canal {
    position: relative;
    height: 62px;
    margin: 14px 14px 4px;
  }
  .canal::before,
  i {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    top: 8px;
    height: 12px;
    border-radius: var(--r);
    background: var(--suave);
  }
  i {
    transform: scaleX(var(--ate));
    transform-origin: left;
    background: color-mix(in srgb, var(--cor) 45%, var(--papel));
    animation: corre 800ms var(--curva);
  }
  @keyframes corre {
    from {
      transform: scaleX(0);
    }
  }
  button {
    position: absolute;
    top: 0;
    width: var(--alvo);
    min-height: 48px;
    margin-left: -22px;
    display: grid;
    justify-items: center;
    align-content: start;
    gap: 9px;
    font-size: 13px;
    font-weight: 600;
  }
  button b {
    width: 26px;
    height: 26px;
    border: 5px solid var(--papel);
    border-radius: 50%;
    background: var(--cor);
    box-shadow: 0 0 0 1.5px var(--cor);
    transition: transform 180ms var(--curva);
  }
  .sim b {
    transform: scale(1.18);
  }
  p {
    min-height: 21px;
  }
</style>
