<script lang="ts">
  import type { Lancamento, Par } from '../dinheiro/tipos';
  import Tubo from '../dinheiro/Tubo.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import Icone from '../pecas/Icone.svelte';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Linha from './Linha.svelte';
  import { fatias, LADOS, type Lado } from './rio';
  /** Todo total abre no que ele é feito, e cada parte abre nos lançamentos. */
  interface Props { itens: Lancamento[]; lado: Lado; total: Par['valor']; quando: string; de: Origem; onfecha: () => void; onver: (l: Lancamento, de: Origem) => void }
  const { itens, lado, total, quando, de, onfecha, onver }: Props = $props();
  const v = $derived(fatias(itens, lado));
  let aberta = $state<string | null>(null);
  let quantos = $state(20);
  const f = $derived(v.find((x) => x.nome === aberta));
</script>

<Pop titulo="{LADOS[lado].t}: {reais(total)}" sub={quando} tipo="gaveta" {de} largura={460} {onfecha}>
  {#snippet children()}
    {#if f}
      <button class="bt link volta" onclick={() => (aberta = null)}><Icone nome="esq" t={18} />Todas as partes</button>
      <h3>{f.nome}, {reais(f.valor)}</h3>
      <ul class="itens">{#each f.itens.slice(0, quantos) as l, i (l.id)}<Linha {l} {i} {onver} />{/each}</ul>
      {#if f.itens.length > quantos}<button class="bt todo" onclick={() => (quantos += 50)}>Mostrar mais {Math.min(50, f.itens.length - quantos)} de {f.itens.length - quantos}</button>{/if}
    {:else}
      <ul class="partes">
        {#each v as x, i (x.nome)}<li class="sobe" style:--i={i}><button data-foco={i === 0 || undefined} onclick={() => { aberta = x.nome; quantos = 20; }}><span class="linha larga"><b>{x.nome}</b><b>{reais(x.valor)}</b></span><Tubo p={x.valor / Math.max(1, v[0]!.valor)} cor={LADOS[lado].tipo === 'entrada' ? 'var(--cor)' : 'var(--tinta-2)'} alto={10} /><small>{Math.round((x.valor * 100) / Math.max(1, total))}% do total, {plural(x.itens.length, 'lançamento', 'lançamentos')}</small></button></li>
        {:else}<li class="apoio">Nada aqui neste mês.</li>{/each}
      </ul>
    {/if}
  {/snippet}
</Pop>

<style>
  .partes {
    display: grid;
    gap: 4px;
    margin-inline: -12px;
  }
  .partes button {
    display: grid;
    gap: 7px;
    width: 100%;
    padding: 12px;
    border-radius: var(--r);
  }
  .partes button:hover {
    background: var(--nevoa);
  }
  b {
    font-weight: 600;
  }
  small {
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .volta {
    margin-left: -10px;
  }
  .itens {
    margin: 8px -10px 12px;
  }
</style>
