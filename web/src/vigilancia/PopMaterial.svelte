<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, horaDe } from '../nucleo/tempo';
  import type { Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import type { Pacote } from './dados';
  import PopPacote from './PopPacote.svelte';

  /** O material esterilizado desta consulta: o número da etiqueta entra aqui e o pacote diz se pode usar. */
  interface Props { atendimento: { id: Id; nome: string }; paciente: Id; escreve: boolean; de: Origem; onfecha: () => void }
  const { atendimento, paciente, escreve, de, onfecha }: Props = $props();
  let l = $state.raw<Pacote[] | null>(null);
  let erro = $state('');
  let codigo = $state('');
  let ve = $state.raw<{ codigo: string; de: Origem } | null>(null);
  const daqui = $derived((l ?? []).filter((x) => x.usado?.atendimento_id === atendimento.id));
  const inteiro = $derived(/\d+\D+\d+/.test(codigo));
  async function busca(): Promise<void> {
    try {
      l = (await le<{ itens: Pacote[] }>(`/pacientes/${paciente}/pacotes`)).itens;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => void busca());
</script>

{#if ve}
  <PopPacote codigo={ve.codigo} atendimento={escreve ? atendimento : undefined} de={ve.de} onmudou={() => { codigo = ''; void busca(); }} onfecha={() => (ve = null)} />
{:else}
  <Pop capa="estoque" titulo="Material esterilizado" sub="Usado em {atendimento.nome} nesta {pal.ato}." {de} largura={400} {onfecha}>
    {#if escreve}
      <form onsubmit={(e) => { e.preventDefault(); if (inteiro) ve = { codigo: codigo.trim(), de: origemDe(e.submitter) }; }}>
        <label class="campo cresce"><span>Número da etiqueta</span><input class="entrada" autocomplete="off" placeholder="214-03" bind:value={codigo} /></label>
        <button class="bt tinta" disabled={!inteiro}>Conferir</button>
      </form>
    {/if}
    {#if erro}<p class="erro" role="alert">{erro}</p>
    {:else if !l}<Osso n={2} />
    {:else if daqui.length}
      <ul>{#each daqui as x, i (x.id)}<li class="sobe" style:--i={i}><button onclick={(e) => (ve = { codigo: x.codigo, de: origemDe(e) })}><b>{x.codigo}</b><span class="cresce">{x.o_que}</span>{#if x.recolhido}<span class="ruim">Recolhido depois</span>{:else}<small>{horaDe(x.usado!.quando, sessao.fuso)}, vale até {diaCheio(x.vence_em)}</small>{/if}</button></li>{/each}</ul>
    {:else}<p class="apoio">Nenhum pacote nesta {pal.ato} ainda.</p>{/if}
  </Pop>
{/if}

<style>
  form {
    display: flex;
    align-items: end;
    gap: 8px;
    margin-bottom: 12px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  li button {
    display: flex;
    align-items: baseline;
    gap: 12px;
    width: 100%;
    min-height: 44px;
    padding: 10px 0;
    text-align: left;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--texto-3);
  }
  .ruim {
    color: var(--critico);
    font-weight: 600;
  }
</style>
