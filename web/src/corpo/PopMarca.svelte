<script lang="ts">
  import type { Marca } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import { corDaForca, nomeDaMarca, textoDaForca, TIPOS } from './dados';

  /** A dor num ponto. O corpo atrás muda junto com a força. */
  interface Props { m: Marca; nova: boolean; de: Origem; leitura: boolean; onfecha: () => void; onguarda: (m: Marca) => void; ontira: (m: Marca) => void }
  let { m = $bindable(), nova, de, leitura, onfecha, onguarda, ontira }: Props = $props();
  const DESDE = ['hoje', 'há 1 semana', 'há 1 mês', 'há mais de 3 meses'];
</script>

<Pop titulo={nomeDaMarca(m)} sub={leitura ? (m.desde ?? '') : nova ? 'Quanto dói agora?' : (m.desde ?? 'Quanto dói agora?')} {de} largura={340} {onfecha}>
  {#snippet children(fecha)}
    <form class="pilha" onsubmit={(e) => { e.preventDefault(); if (!leitura) onguarda($state.snapshot(m)); fecha(); }}>
      <div class="forca" style:--c={corDaForca(m.forca)}>
        <output style:color={textoDaForca(m.forca)}>{m.forca}</output>
        <input type="range" min="0" max="10" step="1" aria-label="Força da dor, de 0 a 10" disabled={leitura} data-foco bind:value={m.forca} style:--v="{(m.forca ?? 0) * 10}%" />
      </div>
      <div class="fichas" role="group" aria-label="Como é a dor">
        {#each TIPOS as t (t)}<button type="button" class={{ sim: m.tipo === t }} aria-pressed={m.tipo === t} disabled={leitura} onclick={() => (m.tipo = m.tipo === t ? null : t)}>{t}</button>{/each}
      </div>
      <div class="fichas miuda" role="group" aria-label="Desde quando">
        {#each DESDE as d (d)}<button type="button" class={{ sim: m.desde === d }} aria-pressed={m.desde === d} disabled={leitura} onclick={() => (m.desde = m.desde === d ? null : d)}>{d}</button>{/each}
      </div>
      {#if !leitura || m.nota}<input class="entrada" aria-label="Observação" placeholder="Observação, se tiver" maxlength="200" readonly={leitura} value={m.nota ?? ''} oninput={(e) => (m.nota = e.currentTarget.value.trim() || null)} />{/if}
      <div class="linha">
        {#if !leitura && !nova}<button type="button" class="bt critico" onclick={() => { ontira(m); fecha(); }}>Tirar</button>{/if}
        <button class="bt tinta cresce">{leitura ? 'Fechar' : nova ? 'Marcar' : 'Pronto'}</button>
      </div>
    </form>
  {/snippet}
</Pop>

<style>
  .forca {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  output {
    min-width: 46px;
    font-size: 30px;
    font-weight: 600;
    letter-spacing: -0.04em;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    transition: color 180ms;
  }
  input[type='range'] {
    flex: 1;
    height: var(--alvo);
    margin: 0;
    appearance: none;
    background: none;
    cursor: pointer;
  }
  input[type='range']::-webkit-slider-runnable-track {
    height: 10px;
    border-radius: var(--r-p);
    background: linear-gradient(90deg, var(--c) var(--v), var(--linha) var(--v));
  }
  input[type='range']::-moz-range-track {
    height: 10px;
    border-radius: var(--r-p);
    background: linear-gradient(90deg, var(--c) var(--v), var(--linha) var(--v));
  }
  input[type='range']::-webkit-slider-thumb {
    appearance: none;
    width: 28px;
    height: 28px;
    margin-top: -9px;
    border: 3px solid var(--c);
    border-radius: 50%;
    background: var(--papel);
    box-shadow: 0 2px 8px rgb(20 20 22 / 0.2);
  }
  input[type='range']::-moz-range-thumb {
    width: 22px;
    height: 22px;
    border: 3px solid var(--c);
    border-radius: 50%;
    background: var(--papel);
  }
  .fichas {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .fichas button {
    min-height: var(--alvo);
    padding: 0 10px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 13px;
    font-weight: 600;
    text-align: center;
  }
  .miuda button {
    font-weight: 500;
    font-size: 13px;
  }
  .fichas .sim {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
</style>
