<script lang="ts">
  import { onMount } from 'svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import type { Centavos, Dia, Id } from '../nucleo/tipos';
  import type { Nome } from '../dinheiro/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import type { Balcao } from './chave';

  /** O que foi atendido e ninguém pôs numa conta. Não soma no dinheiro: a tela diz quantos são e leva até eles. */
  const { de, ate, esconde = false }: { de?: Dia; ate?: Dia; esconde?: boolean } = $props();
  interface Feito { id: Id; compromisso_id: Id | null; paciente: Nome; nome: string; dia: Dia; valor: Centavos }
  const f = new Fonte(() => le<{ n: number; soma: Centavos; itens: Feito[] }>(`/balcao/sem-conta${de && ate ? `?de=${de}&ate=${ate}` : ''}`));
  onMount(() => vigia(['producao', 'caixa', 'compromisso', 'pacote_vendido'], f.busca));
  $effect(() => {
    void [de, ate];
    void f.busca();
  });
  const recebe = sessao.pode('ReceberNoBalcao') || sessao.pode('EditarFinanceiro');
  const d = $derived(f.dado);
  let lista = $state.raw<Origem | null>(null);
  let cobra = $state.raw<{ visita?: Id | undefined; b: Balcao; de: Origem } | null>(null);
  async function abre(x: Feito, o: Origem): Promise<void> {
    try {
      cobra = { visita: x.compromisso_id ?? undefined, b: await le<Balcao>(x.compromisso_id ? `/balcao/${x.compromisso_id}` : `/balcao/paciente/${x.paciente.id}`), de: o };
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

{#if d?.n}
  <div class="aviso linha quebra sobe"><p class="cresce"><b>{d.n === 1 ? '1 atendimento feito está sem conta' : `${d.n} atendimentos feitos estão sem conta`}{esconde ? '' : `, ${reais(d.soma)}`}.</b> {d.n === 1 ? 'Ele não soma' : 'Eles não somam'} no que falta entrar.</p><button class="bt" onclick={(e) => (lista = origemDe(e))}>Ver {d.n === 1 ? 'qual' : 'quais'}</button></div>
{/if}
{#if lista && d}
  <Pop titulo="Atendidos e sem conta" sub="Receba, ou veja com quem atendeu se era para cobrar." tipo="gaveta" largura={460} de={lista} onfecha={() => (lista = null)}>
    {#snippet children()}
      <ul>
        {#each d.itens as x (x.id)}<li class="linha"><span class="cresce"><b>{x.paciente.nome}</b><small>{x.nome}, {diaCurto(x.dia)}</small></span><b class="v">{reais(x.valor)}</b>{#if recebe}<button class="bt" aria-label="Receber de {x.paciente.nome}, {reais(x.valor)}" onclick={(e) => abre(x, origemDe(e))}>Receber</button>{/if}</li>
        {:else}<li class="apoio">Nenhum. Está tudo em conta.</li>{/each}
      </ul>
      {#if d.n > d.itens.length}<p class="miudo">Estes são os {d.itens.length} mais novos, de {d.n}.</p>{/if}
    {/snippet}
  </Pop>
{/if}
{#if cobra}{const c = $derived(cobra)}{#await import('./PopReceber.svelte') then { default: PopReceber }}<PopReceber compromisso={c.visita} b={c.b} de={c.de} onfecha={() => (cobra = null)} onmudou={f.busca} />{/await}{/if}

<style>
  li {
    min-height: 52px;
    padding: 8px 0;
    border-bottom: 1px solid var(--linha);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .v {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
