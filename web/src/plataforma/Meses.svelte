<script lang="ts">
  import { reais } from '../nucleo/dinheiro';
  import { mesAno, mesCurto, type MesDeReceita } from './empresa';

  /** Um ano de receita, mês a mês. Tocar num mês conta a história dele ali em cima. As setas andam. */
  const { meses, vez, onmuda }: { meses: MesDeReceita[]; vez: number; onmuda: (i: number) => void } = $props();
  let caixa: HTMLElement;
  const topo = $derived(Math.max(1, ...meses.map((m) => m.fim)));
  function anda(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const i = Math.max(0, Math.min(meses.length - 1, vez + d));
    onmuda(i);
    caixa.querySelectorAll('button')[i]?.focus();
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div class="meses" role="radiogroup" aria-label="Receita por mês" bind:this={caixa} onkeydown={anda}>{#each meses as m, i (m.mes)}<button role="radio" aria-checked={i === vez} tabindex={i === vez ? 0 : -1} aria-label="{mesAno(m.mes)}: {reais(m.fim)}, {m.clinicas} clínicas" onclick={() => onmuda(i)}><b>{reais(m.fim)}</b><i style:--p={m.fim / topo}></i><span>{mesCurto(m.mes)}{#if i === 0 || m.mes.slice(5, 7) === '01'}<em>&nbsp;{m.mes.slice(2, 4)}</em>{/if}</span></button>{/each}</div>

<style>
  .meses {
    display: flex;
    gap: 2px;
  }
  button {
    flex: 1;
    display: grid;
    grid-template: 20px 64px 24px / minmax(0, 1fr);
    justify-items: center;
    align-items: end;
    min-width: 0;
    border-radius: var(--r);
    color: var(--tinta-2);
    font-size: 12.5px;
    transition: background-color 140ms;
  }
  button:hover {
    background: var(--nevoa);
  }
  b {
    font-size: 12px;
    font-weight: 550;
    white-space: nowrap;
    opacity: 0;
  }
  button:nth-last-child(-n + 2) b {
    justify-self: end;
  }
  button:first-child b {
    justify-self: start;
  }
  button:hover b,
  button:focus-visible b,
  [aria-checked='true'] b {
    opacity: 1;
  }
  .meses:has(button:hover) [aria-checked='true']:not(:hover) b {
    opacity: 0;
  }
  i {
    width: min(26px, 70%);
    height: 58px;
    border-radius: 4px 4px 0 0;
    background: #c9cacb;
    clip-path: inset(calc((1 - var(--p)) * 100%) 0 0 round 4px 4px 0 0);
  }
  [aria-checked='true'] {
    color: var(--tinta);
    font-weight: 600;
  }
  [aria-checked='true'] i {
    background: var(--cor);
  }
  span {
    align-self: center;
    white-space: nowrap;
  }
  @media (max-width: 700px) {
    button:first-child span {
      justify-self: start;
    }
  }
  em {
    font-style: normal;
  }
  @media (max-width: 760px) {
    em {
      display: none;
    }
  }
  @media (max-width: 360px) {
    .meses {
      gap: 0;
    }
  }
</style>
