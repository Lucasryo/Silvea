<script lang="ts">
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { Balcao } from './chave';
  import { quanto, saida, type Saiu } from './saida.svelte';

  /** Quem terminou e ainda não pagou, com o valor e o botão que recebe. O nome abre o horário, se a tela souber abrir. */
  interface Props { onabre?: ((id: Id, de: Origem) => void) | undefined; /** Quantos cabem antes de pedir os outros. */ cabem?: number }
  const { onabre, cabem = 5 }: Props = $props();
  $effect(() => saida.liga());
  let todos = $state(false);
  const vistos = $derived(todos ? saida.itens : saida.itens.slice(0, cabem));
  /** Fora da lista: quem acaba de pagar sai dela, e a janela ainda tem o recibo para dar. */
  let pop = $state.raw<{ id: Id; b: Balcao; de: Origem } | null>(null);
  const abriu = $derived(pop !== null);
  $effect(() => {
    if (!abriu) return;
    saida.recebendo = true;
    return () => (saida.recebendo = false);
  });
  async function mudou(id: Id): Promise<void> {
    void saida.busca();
    const b = await le<Balcao>(`/balcao/${id}`).catch(() => null);
    if (b && pop?.id === id) pop = { ...pop, b };
  }
  const diz = (x: Saiu): string => `Saiu às ${horaDe(x.terminou_em, sessao.fuso)}${x.conta.abertas.some((a) => a.atrasado) ? ', tem conta vencida' : ''}`;
</script>

<ul>
  {#each vistos as x (x.id)}
    {const p = $derived(x.conta.paciente)}
    <li class="sobe">
      {#if onabre}<button class="quem" onclick={(e) => onabre(x.id, origemDe(e))}><b class="corta">{p.nome}</b><small class="corta">{diz(x)}</small></button>
      {:else}<span class="quem"><b class="corta">{p.nome}</b><small class="corta">{diz(x)}</small></span>{/if}
      <button class="bt" aria-label="Receber {reais(quanto(x.conta))} de {p.nome}" onclick={(e) => (pop = { id: x.id, b: x.conta, de: origemDe(e) })}>Receber {reais(quanto(x.conta))}</button>
    </li>
  {/each}
</ul>
{#if saida.itens.length > cabem && !todos}<button class="bt solto" onclick={() => (todos = true)}>Mostrar {saida.itens.length - cabem === 1 ? 'mais 1' : `os outros ${saida.itens.length - cabem}`}</button>{/if}
{#if pop}{const x = $derived(pop)}{#await import('./PopReceber.svelte') then { default: PopReceber }}<PopReceber compromisso={x.id} b={x.b} de={x.de} onfecha={() => (pop = null)} onmudou={() => mudou(x.id)} />{/await}{/if}

<style>
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 48px;
  }
  .quem {
    flex: 1;
    min-width: 0;
    padding: 5px 2px;
    border-radius: var(--r);
    line-height: 1.35;
    text-align: left;
  }
  button.quem:hover {
    background: var(--nevoa);
  }
  b {
    display: block;
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .bt {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
