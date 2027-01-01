<script lang="ts">
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { mesFalado } from '../dinheiro/mes';
  import type { Mes } from '../dinheiro/tipos';
  import { le } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { quemFechou, type CaixaDoMes } from './mes';

  /** Um mês que acabou: se está fechado, por quem, e o botão que fecha ou reabre. */
  const { mes, onmudou }: { mes: Mes; onmudou: () => void } = $props();
  const f = new Fonte(() => le<CaixaDoMes>(`/caixa/mes?mes=${mes}`));
  $effect(() => {
    void mes;
    void f.busca();
    return vigia(['caixa', 'nota', 'recibo', 'repasse'], () => void f.busca());
  });
  const d = $derived(f.dado?.mes === mes ? f.dado : null);
  const nome = $derived(alta(mesFalado(mes, sessao.hoje)));
  const edita = $derived(sessao.pode('EditarFinanceiro'));
  let pop = $state.raw<Origem | null>(null);
</script>

{#if d && !d.corre}
  <div class={['do-mes surge', { fechado: d.fechado }]}>
    <span class="cresce"><b>{nome} está {d.fechado ? 'fechado' : 'aberto'}</b><small>{d.fechado ? `${quemFechou(d.fechado, sessao.fuso)}. O que mudar agora cai no mês aberto` : 'Feche quando mandar ao contador: os números deixam de mudar'}</small></span>
    {#if edita}<button class="bt" onclick={(e) => (pop = origemDe(e))}>{d.fechado ? 'Reabrir' : `Fechar ${mesFalado(mes, sessao.hoje)}`}</button>{/if}
  </div>
{/if}
{#if pop && d}{const de = $derived(pop)}{#await import('./PopMes.svelte') then { default: PopMes }}<PopMes {d} {de} onfecha={() => (pop = null)} onmudou={() => { onmudou(); return f.busca(); }} />{/await}{/if}

<style>
  .do-mes {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 56px;
    padding: 8px 14px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
  }
  .fechado {
    background: var(--nevoa);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .bt {
    flex: none;
  }
  @media (max-width: 440px) {
    .do-mes {
      flex-wrap: wrap;
    }
    .cresce {
      flex-basis: 100%;
    }
    .bt {
      width: 100%;
    }
  }
</style>
