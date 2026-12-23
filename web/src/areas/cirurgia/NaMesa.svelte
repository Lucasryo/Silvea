<script lang="ts">
  import { onMount } from 'svelte';
  import { vigia } from '../../dinheiro/fonte.svelte';
  import { le, recado } from '../../nucleo/api';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, partes } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Mesa from './Mesa.svelte';
  import Prepara from './Prepara.svelte';
  import { quandoDe, SITUACAO, type Cirurgia } from './regra';

  /** A cirurgia dentro da consulta: a que está aberta já vem aberta. Sem nenhuma, prepara uma ou lê as de antes. */
  interface Props { paciente: Id; nome: string; atendimento: Id | null; leitura: boolean; onmudou?: () => void }
  const { paciente, nome, atendimento, leitura, onmudou = () => {} }: Props = $props();
  let l = $state.raw<Cirurgia[] | null>(null);
  let erro = $state('');
  let quis = $state<Id | 'nova' | 'lista' | null>(null);
  const busca = (): Promise<void> => le<{ itens: Cirurgia[] }>(`/pacientes/${paciente}/cirurgias`).then((r) => { l = r.itens; erro = ''; }, (e: unknown) => void (erro = recado(e)));
  onMount(() => {
    void busca();
    return vigia(['cirurgia'], () => void busca());
  });
  const edita = $derived(!leitura && sessao.pode('EditarProntuario'));
  const aberta = $derived(l?.find((c) => c.situacao !== 'encerrada'));
  const qual = $derived(quis === 'lista' || quis === 'nova' ? null : (quis ?? aberta?.id ?? null));
  const dia = (c: Cirurgia): string => { const q = quandoDe(c) ?? c.encerrada?.quando; return q ? diaCheio(partes(q, sessao.fuso).dia) : 'Sem data'; };
  const mudou = (): void => void (busca(), onmudou());
</script>

{#if erro && !l}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else if !l}<Osso n={5} alto={52} />
{:else if quis === 'nova' || (!l.length && edita)}
  <div class="nova"><h2>Preparar a cirurgia de {nome}</h2><Prepara paciente={{ id: paciente, nome }} {atendimento} onpronto={(c) => { quis = c.id; mudou(); }} />{#if l.length}<button class="bt solto" onclick={() => (quis = null)}>Voltar</button>{/if}</div>
{:else if qual}
  {#if l.length > 1}<button class="bt solto outras" onclick={() => (quis = 'lista')}>{l.length === 2 ? 'A outra cirurgia' : `As outras ${l.length - 1} cirurgias`}</button>{/if}
  {#key qual}<Mesa id={qual} {leitura} barra={62} onmudou={mudou} />{/key}
{:else}
  <div class="linha larga alto"><h2>Cirurgias</h2>{#if edita}<button class="bt tinta" onclick={() => (quis = 'nova')}>Preparar cirurgia</button>{/if}</div>
  {#if !l.length}<p class="apoio">{nome} não fez cirurgia aqui.</p>{/if}
  <ul>{#each l as c (c.id)}<li><button onclick={() => (quis = c.id)}><span class="dia">{dia(c)}</span><span class="cresce"><b>{c.procedimento}</b><small>{c.encerrada ? `por ${c.encerrada.por}` : ''}</small></span><span class={['etiqueta', { cor: c.situacao === 'andando', feito: c.situacao === 'encerrada' }]}>{SITUACAO[c.situacao]}</span></button></li>{/each}</ul>
{/if}

<style>
  .nova {
    max-width: 520px;
  }
  h2 {
    margin-bottom: 14px;
  }
  .alto h2 {
    margin: 0;
  }
  .outras {
    margin: -6px 0 8px -13px;
    color: var(--tinta-2);
  }
  ul {
    margin-top: 12px;
  }
  li button {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 52px;
    padding: 6px 8px;
    border-top: 1px solid var(--linha);
  }
  li button:hover {
    background: var(--nevoa);
  }
  .dia {
    width: 84px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
