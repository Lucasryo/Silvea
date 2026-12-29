<script lang="ts">
  import type { Orcamento } from '../dinheiro/tipos';
  import { detalheFalado } from '../dinheiro/detalhe';
  import { reais } from '../nucleo/dinheiro';
  /** A conta como o servidor devolveu. */
  const { o }: { o: Orcamento } = $props();
  const iguais = $derived(o.valor_das_parcelas.every((v) => v === o.valor_das_parcelas[0]));
</script>

<ul>
  {#each o.itens as x, i (x.ordem)}{const explica = $derived(detalheFalado(x.descricao, x.detalhe))}<li class="sobe" style:--i={i}><span class="cresce"><b>{x.descricao}</b>{#if x.quantidade > 1 || explica}<small>{[x.quantidade > 1 ? `${x.quantidade} de ${reais(x.preco)}` : '', explica].filter(Boolean).join(', ')}</small>{/if}</span><span>{reais(x.preco * x.quantidade)}</span></li>{/each}
  {#if o.desconto}<li class="menos"><span class="cresce">Desconto</span><span>{'\u2212'} {reais(o.desconto)}</span></li>{/if}
  <li class="total"><span class="cresce">A pagar{#if o.parcelas > 1}<small>{iguais ? `${o.parcelas}x de ${reais(o.valor_das_parcelas[0]!)}` : `${o.parcelas} parcelas: ${o.valor_das_parcelas.map(reais).join(', ')}`}</small>{/if}</span><strong>{reais(o.a_pagar)}</strong></li>
</ul>

<style>
  li {
    display: flex;
    align-items: baseline;
    gap: 14px;
    padding: 11px 0;
    border-bottom: 1px solid var(--linha);
    font-variant-numeric: tabular-nums;
  }
  li:last-child {
    border: 0;
  }
  b {
    font-weight: 500;
  }
  small {
    display: block;
    font-size: 13px;
    font-weight: 400;
    color: var(--tinta-2);
  }
  .menos {
    color: var(--tinta-2);
  }
  .total {
    font-weight: 600;
  }
  strong {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
</style>
