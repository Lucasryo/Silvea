<script lang="ts">
  import { flushSync, onMount } from 'svelte';
  import { mesFalado, nomeMes } from '../dinheiro/mes';
  import type { Mes } from '../dinheiro/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { alto, coluna, teto, type DoMes } from './regra';

  /**
   * Treze meses lado a lado: âmbar entrou, cinza saiu. Sem extrato, as colunas são só o contorno do que vai aparecer; o
   * arquivo chega e elas se enchem no mesmo lugar. Cada mês é um botão, e as setas andam entre eles.
   */
  const { meses, mes, onmuda, enche = false }: { meses: DoMes[]; mes: Mes | null; onmuda: (m: Mes) => void; enche?: boolean } = $props();
  const v = $derived(coluna(meses, sessao.hoje.slice(0, 7)));
  const topo = $derived(teto(meses));
  let olha = $state<Mes | null>(null);
  let caixa: HTMLDivElement;
  onMount(() => caixa.scrollTo(caixa.scrollWidth, 0));
  // O contorno de quando não há nada: um ano qualquer, sem prometer número.
  const RISCO = [46, 52, 40, 58, 63, 55, 70, 62, 74, 66, 80, 72, 60];
  const RISCO_SAI = [38, 41, 36, 44, 47, 45, 49, 52, 50, 55, 53, 57, 40];
  const diz = (m: DoMes): string => `${alta(mesFalado(m.mes, sessao.hoje))}: entrou ${reais(m.entrou)}, saiu ${reais(m.saiu)}${m.quantas_sem_nome ? `, ${plural(m.quantas_sem_nome, 'linha sem nome', 'linhas sem nome')}` : ''}`;
  function anda(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    for (let i = v.findIndex((x) => x.mes === mes) + d; v[i]; i += d) {
      if (!v[i]!.m) continue;
      flushSync(() => onmuda(v[i]!.mes));
      return caixa.querySelector<HTMLElement>(`[data-mes="${v[i]!.mes}"]`)?.focus();
    }
  }
  const visto = $derived(v.find((x) => x.mes === (olha ?? ''))?.m ?? null);
  const onde = $derived((v.findIndex((x) => x.mes === olha) + 0.5) / v.length);
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div bind:this={caixa} class={['meses', { vazio: !meses.length, enche }]} role="radiogroup" aria-label="Mês" onkeydown={anda} onpointerleave={() => (olha = null)}>
  {#each v as { mes: x, m }, i (x)}
    {#if m}
      <button role="radio" aria-checked={x === mes} tabindex={x === mes ? 0 : -1} data-mes={x} aria-label={diz(m)} style:--i={i} onclick={() => onmuda(x)} onpointerenter={(e) => e.pointerType === 'mouse' && (olha = x)}>
        <span class="par"><i class="entra" style:height="{alto(m.entrou, topo) * 100}%"></i><i class="sai" style:height="{alto(m.saiu, topo) * 100}%"></i></span>
        <span class={['nome', { falta: m.quantas_sem_nome }]}>{nomeMes(x).slice(0, 3)}</span>
      </button>
    {:else}
      <span class="buraco" style:--i={i} title={meses.length ? `${alta(mesFalado(x, sessao.hoje))}: sem extrato` : undefined}>
        <span class="par"><i style:height="{meses.length ? 5 : RISCO[i]}%"></i><i style:height="{meses.length ? 5 : RISCO_SAI[i]}%"></i></span>
        <span class="nome">{nomeMes(x).slice(0, 3)}</span>
      </span>
    {/if}
  {/each}
  {#if visto && visto.mes !== mes}
    <div class="diz" aria-hidden="true" style:left="clamp(88px, {onde * 100}%, calc(100% - 88px))"><b>{alta(mesFalado(visto.mes, sessao.hoje))}</b><span><i class="entra"></i>Entrou <b>{reais(visto.entrou)}</b></span><span><i class="sai"></i>Saiu <b>{reais(visto.saiu)}</b></span></div>
  {/if}
</div>

<style>
  .meses {
    position: relative;
    display: grid;
    grid-template-columns: repeat(13, minmax(0, 1fr));
    height: 168px;
  }
  button,
  .buraco {
    display: grid;
    grid-template-rows: 1fr auto;
    gap: 6px;
    min-width: 0;
    padding: 8px 0 6px;
    border: 0;
    border-radius: var(--r);
    background: none;
    cursor: pointer;
    transition: background-color 160ms;
  }
  .buraco {
    cursor: default;
  }
  button:hover {
    background: var(--nevoa);
  }
  button[aria-checked='true'] {
    background: var(--suave);
  }
  .par {
    display: flex;
    align-items: flex-end;
    justify-content: center;
    gap: 2px;
    min-height: 0;
    border-bottom: 1px solid var(--linha-forte);
  }
  .par i {
    width: min(16px, 34%);
    border-radius: 4px 4px 0 0;
    transform-origin: 0 100%;
    transition: height 620ms var(--curva);
  }
  button .par i {
    animation: enche 700ms calc(var(--i) * 45ms) var(--curva) backwards;
  }
  .entra {
    background: var(--cor);
  }
  .sai {
    background: var(--tinta-2);
  }
  .buraco i {
    border: 1px dashed var(--linha-forte);
    border-bottom: 0;
  }
  .enche .buraco i {
    animation: chama 1.1s calc(var(--i) * 70ms) ease-in-out infinite alternate;
  }
  .nome {
    overflow: hidden;
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 500;
    text-align: center;
  }
  [aria-checked='true'] .nome {
    color: var(--tinta);
    font-weight: 700;
  }
  /* Mês que ainda tem linha sem nome: o traço embaixo dele. O leitor de tela ouve quantas. */
  .falta {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 3px;
  }
  .diz {
    position: absolute;
    bottom: calc(100% - 12px);
    z-index: 2;
    display: grid;
    gap: 2px;
    width: max-content;
    padding: 8px 12px;
    border: 1px solid var(--linha);
    border-radius: 9px;
    background: var(--papel);
    box-shadow: var(--sombra);
    font-size: 13px;
    pointer-events: none;
    translate: -50% 0;
    animation: surge 160ms ease-out;
  }
  .diz span {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--tinta-2);
  }
  .diz span b {
    margin-left: auto;
    padding-left: 12px;
    color: var(--tinta);
  }
  .diz i {
    width: 8px;
    height: 8px;
    border-radius: 3px;
  }
  @keyframes enche {
    from {
      transform: scaleY(0.01);
    }
  }
  @keyframes chama {
    to {
      border-color: var(--cor);
      background: var(--suave);
    }
  }
  @media (max-width: 480px) {
    .nome {
      font-size: 11px;
      letter-spacing: -0.03em;
    }
  }
  /* No celular mais estreito os meses rolam, e o de agora fica à vista. */
  @media (max-width: 360px) {
    .meses {
      grid-template-columns: repeat(13, 27px);
      overflow-x: auto;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .par i {
      animation: none !important;
      transition: none;
    }
  }
</style>
