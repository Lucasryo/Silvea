<script lang="ts">
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { contas, type Balcao } from './chave';

  /** No horário aberto: quanto falta receber desta visita, ou quanto já entrou. */
  const { compromisso }: { compromisso: Id } = $props();
  let b = $state.raw<Balcao | null>(null);
  let pop = $state<Origem | null>(null);
  const ve = $derived(sessao.pode('ReceberNoBalcao'));
  const busca = (): void => void le<Balcao>(`/balcao/${compromisso}`).then((x) => (b = x), () => {});
  $effect(() => {
    if (ve) busca();
  });
  const falta = $derived(b ? contas(b).reduce((s, c) => s + c.valor, 0) : 0);
  const veio = $derived(b ? b.recebidas.reduce((s, r) => s + r.valor, 0) : 0);
  const venceu = $derived(b?.abertas.some((a) => a.atrasado) ?? false);
</script>

{#if b}
  <button class={['falta sobe', { venceu }]} onclick={(e) => (pop = origemDe(e))}><Icone nome={falta || !veio ? 'carteira' : 'certo'} t={17} /><span class="cresce"><b>{falta ? `Receber ${reais(falta)}` : veio ? `${reais(veio)} recebidos hoje` : 'Receber um valor'}</b>{#if venceu}<small>Tem conta vencida</small>{:else if falta && veio}<small>{reais(veio)} já entraram hoje</small>{:else if !falta && !veio && b.convenio}<small>{b.convenio} paga esta visita</small>{/if}</span><Icone nome="dir" t={16} /></button>
  {#if pop}{const de = $derived(pop)}{const x = $derived(b)}{#await import('./PopReceber.svelte') then { default: PopReceber }}<PopReceber {compromisso} b={x} {de} onfecha={() => (pop = null)} onmudou={busca} />{/await}{/if}
{/if}

<style>
  .falta {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 46px;
    padding: 7px 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    text-align: left;
    transition: background 160ms, border-color 160ms;
  }
  .falta:hover {
    border-color: var(--linha-forte);
    background: var(--nevoa);
  }
  b {
    display: block;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .venceu small {
    color: var(--critico);
  }
</style>
