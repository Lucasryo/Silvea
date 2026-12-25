<script lang="ts">
  import type { OrcamentoCurto } from '../dinheiro/tipos';
  import { divide, reais } from '../nucleo/dinheiro';
  import { primeiro } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  /** O mesmo valor em mais ou menos vezes. Só mostra a conta: o combinado é o que está no orçamento. */
  const { o, de, onfecha }: { o: OrcamentoCurto; de: Origem; onfecha: () => void } = $props();
  // svelte-ignore state_referenced_locally
  let n = $state(o.parcelas);
  const vezes = $derived([...new Set([1, 2, 3, 4, 5, 6, o.parcelas])].sort((a, b) => a - b));
  const cada = $derived(divide(o.a_pagar, n));
  const alto = (v: number): number => 26 + (98 * divide(o.a_pagar, v)[0]!) / Math.max(1, o.a_pagar);
</script>

<Pop titulo="{reais(o.a_pagar)} em {n === 1 ? 'uma vez' : `${n} vezes`}" sub="{primeiro(o.paciente.nome)}: {o.titulo}" {de} largura={380} {onfecha}>
  {#snippet children()}
    <div class="barras" role="radiogroup" aria-label="Em quantas vezes">
      {#each vezes as v, i (v)}
        <button role="radio" aria-checked={v === n} aria-label="{v} vezes de {reais(divide(o.a_pagar, v)[0]!)}{v === o.parcelas ? ', o combinado' : ''}" data-foco={v === n || undefined} onclick={() => (n = v)}><i class="sobe" style:--i={i} style:height="{alto(v)}px"></i><b>{v}x</b></button>
      {/each}
    </div>
    <p class="grande">{n === 1 ? reais(cada[0]!) : cada[0] === cada[n - 1] ? `${n}x de ${reais(cada[0]!)}` : `${reais(cada[0]!)} na primeira e ${reais(cada[n - 1]!)} na última`}</p>
    <p class="miudo">{n === o.parcelas ? 'É o que está no orçamento.' : `Prévia: o orçamento está em ${o.parcelas === 1 ? 'uma vez' : `${o.parcelas} vezes`}. Para mudar, monte outro.`}</p>
    {#if o.desconto}<p class="apoio desc">Já com {reais(o.desconto)} de desconto sobre {reais(o.total)}.</p>{/if}
  {/snippet}
</Pop>

<style>
  .barras {
    display: flex;
    align-items: flex-end;
    /* No celular estreito as seis colunas ainda têm a largura do dedo. */
    gap: min(8px, 1.25vw);
    height: 164px;
    margin: 6px 0 14px;
  }
  button {
    flex: 1;
    display: grid;
    align-content: end;
    gap: 8px;
    min-width: 40px;
    height: 100%;
    border-radius: var(--r);
    text-align: center;
  }
  i {
    display: block;
    border-radius: var(--r);
    background: var(--suave);
    transition: background-color 180ms;
  }
  button:hover i {
    background: color-mix(in srgb, var(--cor) 30%, var(--papel));
  }
  [aria-checked='true'] i,
  [aria-checked='true']:hover i {
    background: var(--cor);
  }
  b {
    font-size: 13px;
    font-weight: 600;
  }
  .grande {
    font-size: 17px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .desc {
    margin-top: 8px;
  }
</style>
