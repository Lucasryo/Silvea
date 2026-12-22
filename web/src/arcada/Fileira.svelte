<script lang="ts">
  import Icone from '../pecas/Icone.svelte';
  import { BAIXO, CIMA, icone, molde, NOMES, resumo, sinal, tomDe, type Boca, type Dentes } from './dados';
  import silhuetas from './modelo/silhuetas.json';

  /** Todos os dentes em fila, com a silhueta de cada um. É o mapa sem o 3D: funciona no teclado e na tela pequena. */
  interface Props { boca: Boca; dentes: Dentes; aberto: number | null; noPlano: Set<number>; onabre: (n: number, e: Event) => void; onespia: (n: number | null) => void }
  const { boca, dentes, aberto, noPlano, onabre, onespia }: Props = $props();
  const FORMA = silhuetas as Record<string, string>;
</script>

{#snippet metade(l: number[], cima: boolean)}
  <div class="metade">
    {#each l as n (n)}
      {const tom = $derived(tomDe(n, boca[n]!))}
      {const oco = $derived(boca[n]!.falta && !boca[n]!.coroa)}
      <button
        id="dente-{n}"
        class={[tom, { oco, cima }]}
        aria-pressed={aberto === n}
        aria-label="{n}, {NOMES[n % 10]}, {resumo(n, dentes[n]) || 'sem alteração'}{noPlano.has(n) ? ', no plano' : ''}"
        onclick={(e) => onabre(n, e)}
        onpointerenter={() => onespia(n)}
        onpointerleave={() => onespia(null)}
      >
        <svg viewBox={cima ? '-8 -33.5 16 34.5' : '-8 -1 16 34.5'} aria-hidden="true"><path transform="scale({sinal(n) > 0 ? -1 : 1} 1)" d={FORMA[molde(n)]} /></svg>
        <span class={{ plano: noPlano.has(n) }}>{n}{#if tom === 'pede' && dentes[n]}<Icone nome={icone(dentes[n]).nome} t={11} peso={2.4} />{:else if tom}<Icone nome="certo" t={11} peso={2.4} />{/if}</span>
      </button>
    {/each}
  </div>
{/snippet}

<div class="fileira" role="group" aria-label="Dentes">
  {#each [CIMA, BAIXO] as l, i (i)}
    <div class="arco">{@render metade(l.slice(0, 8), i === 0)}{@render metade(l.slice(8), i === 0)}</div>
  {/each}
</div>

<style>
  .fileira {
    display: grid;
    gap: 2px;
  }
  .arco,
  .metade {
    display: grid;
    grid-template-columns: 1fr 1fr;
    column-gap: 14px;
  }
  .metade {
    grid-template-columns: repeat(8, minmax(0, 1fr));
    column-gap: 0;
  }
  button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    min-height: 50px;
    padding: 3px 0;
    border-radius: var(--r);
    color: var(--tinta-2);
    transition: background-color 180ms;
  }
  button:not(.cima) {
    flex-direction: column-reverse;
    justify-content: flex-end;
  }
  button:hover {
    background: var(--nevoa);
  }
  svg {
    height: var(--alvo);
    width: 100%;
    max-width: 34px;
    transition: transform 220ms var(--curva);
  }
  button:hover svg {
    transform: translateY(-2px);
  }
  path {
    fill: #fff;
    stroke: #9aa39e;
    stroke-width: 0.8;
    transition: fill 320ms, stroke 320ms;
  }
  span {
    display: flex;
    align-items: center;
    gap: 2px;
    font-size: 12px;
    font-weight: 600;
    line-height: 16px;
    font-variant-numeric: tabular-nums;
    border-bottom: 2px solid transparent;
  }
  span :global(svg) {
    width: 11px;
    height: 11px;
    transform: none !important;
  }
  span :global(path) {
    fill: none;
    stroke: currentColor;
    stroke-width: 2.4;
  }
  .plano {
    border-color: var(--cor);
  }
  .pede > svg > path {
    fill: var(--critico-suave);
    stroke: var(--critico);
    stroke-width: 1.1;
  }
  .pede span {
    color: var(--critico);
  }
  .novo > svg > path {
    fill: var(--feito-suave);
    stroke: var(--feito);
    stroke-width: 1.1;
  }
  .novo span {
    color: var(--feito);
  }
  .oco > svg > path {
    fill: none;
    stroke-dasharray: 1.6 1.6;
  }
  [aria-pressed='true'] {
    background: var(--suave) !important;
  }
  [aria-pressed='true'] > svg > path {
    stroke: var(--cor);
    stroke-width: 1.5;
  }
  /* Tela estreita: cada metade da boca vira uma linha, e o dente continua fácil de tocar. */
  @media (max-width: 640px) {
    .fileira {
      gap: 10px;
    }
    .arco {
      grid-template-columns: 1fr;
      row-gap: 4px;
    }
    button {
      min-height: 54px;
    }
  }
</style>
