<script lang="ts">
  import { diaLongo } from '../../nucleo/tempo';
  import type { Dia } from '../../nucleo/tipos';
  import Data from '../../pecas/novas/Data.svelte';
  import { ATALHOS, prazoEm } from './regra';

  /** Quem acerta e até quando. Um toque no nome que já apareceu e um toque no prazo: em pé ninguém digita data. */
  const { quem, ate, nomes, base, onquem, onate }: { quem: string; ate: Dia | null; nomes: string[]; /** De onde contam os dias: hoje, ou o dia da visita. */ base: Dia; onquem: (t: string) => void; onate: (d: Dia) => void } = $props();
  const id = $props.id();
  const solta = $derived(Boolean(ate) && !ATALHOS.some((n) => prazoEm(base, n) === ate));
</script>

<div class="campo"><label for={id}>Quem acerta</label>
  <input {id} class="entrada" maxlength="120" autocomplete="off" enterkeyhint="done" placeholder="Nome ou função" value={quem} oninput={(e) => onquem(e.currentTarget.value)} />
  {#if nomes.length}<div class="linha quebra">{#each nomes as n (n)}<button type="button" class="pilula" aria-pressed={quem.trim().toLowerCase() === n.toLowerCase()} onclick={() => onquem(n)}>{n}</button>{/each}</div>{/if}
</div>
<div class="campo"><span id="{id}a">Até quando</span>
  <div class="linha quebra" role="group" aria-labelledby="{id}a">
    {#each ATALHOS as n (n)}<button type="button" class="pilula" aria-pressed={ate === prazoEm(base, n)} onclick={() => onate(prazoEm(base, n))}>{n} dias</button>{/each}
    <Data nome="Até quando" valor={solta ? ate : null} min={base} dica="Outro dia" curto onmuda={onate} />
  </div>
  {#if ate}<p class="miudo" aria-live="polite">Até {diaLongo(ate)}.</p>{/if}
</div>

<style>
  .linha {
    gap: 6px;
  }
</style>
