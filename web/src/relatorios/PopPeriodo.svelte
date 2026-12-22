<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import type { Origem } from '../pecas/lugar';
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
      <label class="campo"><span>Do dia</span><input class="entrada" type="date" required bind:value={a} /></label>
      <label class="campo"><span>Até o dia</span><input class="entrada" type="date" required bind:value={b} /></label>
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
  .entrada {
    padding-inline: 10px;
    font-size: 15px;
  }
  form .bt,
  .erro {
    grid-column: 1 / -1;
  }
</style>
