<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
  import Data from '../pecas/novas/Data.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { PRONTOS, cabe, periodo } from './leitura';
  import type { Periodo } from './tipos';
  const { p, de, onescolhe, onfecha }: { p: Periodo; de: Origem; onescolhe: (p: Periodo) => void; onfecha: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let a = $state(p.de);
  // svelte-ignore state_referenced_locally
  let b = $state(p.ate);
  const novo = $derived<Periodo>({ de: a, ate: b });
  const certo = $derived(Boolean(a && b) && cabe(novo));
  const este = (q: Periodo): boolean => q.de === p.de && q.ate === p.ate;
</script>

<Pop titulo="De quando?" largura={380} {de} {onfecha}>
  {#snippet children(fecha)}
    <div class="prontos">
      {#each PRONTOS as x (x.v)}{const q = $derived(periodo(x.v, sessao.hoje))}<button class="pilula" aria-pressed={este(q)} onclick={() => { onescolhe(q); fecha(); }}>{alta(x.t)}</button>{/each}
    </div>
    <form onsubmit={(e) => { e.preventDefault(); if (certo) { onescolhe(novo); fecha(); } }}>
      <div class="campo"><span>Do dia</span><Data nome="Do dia" curto valor={a} onmuda={(d) => (a = d)} /></div>
      <div class="campo"><span>Até o dia</span><Data nome="Até o dia" curto valor={b} onmuda={(d) => (b = d)} /></div>
      {#if a && b && !certo}<p class="erro" role="alert">{a > b ? 'O começo está depois do fim.' : 'Cabem até 400 dias de cada vez.'}</p>{/if}
      <button class="bt tinta" disabled={!certo}>Ver estes dias</button>
    </form>
  {/snippet}
</Pop>

<style>
  .prontos {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  form {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px 10px;
    margin-top: 20px;
    padding-top: 18px;
    border-top: 1px solid var(--linha);
  }
  .campo :global(.data) {
    width: 100%;
  }
  .campo :global(.data span) {
    flex: 1;
    text-align: left;
  }
  form .bt,
  .erro {
    grid-column: 1 / -1;
  }
</style>
