<script lang="ts">
  import { naFala, naFolha, pal } from '../areas/palavras.svelte';
  import { le, recado } from '../nucleo/api';
  import { horaDe, partes } from '../nucleo/tempo';
  import { sessao } from '../nucleo/sessao.svelte';
  import { primeiro } from '../nucleo/texto';
  import { origemDe } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import { passos } from './passos.svelte';
  import type { PassoNaLista } from './regra';

  /** O que aconteceu, do mais novo ao mais velho, e o botão de voltar em cada linha. `filtro` é a busca de `/passos`. */
  const { filtro, vazio = 'Nada feito por aqui ainda.' }: { filtro: string; vazio?: string } = $props();
  let itens = $state.raw<PassoNaLista[] | null>(null);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let buscando = $state(false);

  async function busca(mais = false): Promise<void> {
    buscando = true;
    const de = filtro;
    try {
      const r = await le<{ itens: PassoNaLista[]; cursor: string | null }>(`/passos?${de}${mais && cursor ? `&cursor=${cursor}` : ''}`);
      if (de !== filtro) return;
      itens = mais ? [...(itens ?? []), ...r.itens] : r.itens;
      cursor = r.cursor;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
    buscando = false;
  }
  $effect(() => {
    void [filtro, passos.vez];
    void busca();
  });
  const quando = (p: PassoNaLista): string => (partes(p.quando, sessao.fuso).dia === sessao.hoje ? horaDe(p.quando, sessao.fuso) : p.hora);
</script>

{#snippet linha(p: PassoNaLista, i: number)}
  <li class={['sobe', { riscado: p.desfeito, volta: p.desfaz }]} style:--i={Math.min(i, 8)}>
    <time datetime={p.quando}>{quando(p)}</time>
    <span class="oque">
      <b>{naFolha(p.titulo)}</b>
      {#if p.detalhe}<span class="mudou">{naFolha(naFala(p.detalhe, 'dono'))}</span>{/if}
      <small>{p.desfeito ? `Desfeito por ${p.desfeito.por ? primeiro(p.desfeito.por) : 'alguém'}, ${p.desfeito.hora}` : (p.quem ?? `O ${pal.dono}, pelo celular`)}</small>
    </span>
    {#if p.pode_desfazer}<button class="bt pequeno" onclick={(e) => passos.volta(p.id, false, origemDe(e))}>Desfazer</button>
    {:else if p.pode_refazer}<button class="bt pequeno solto" onclick={(e) => passos.volta(p.id, true, origemDe(e))}>Refazer</button>{/if}
  </li>
{/snippet}

{#if erro}<p class="erro" role="alert">{erro} <button class="link" onclick={() => busca()}>Tentar de novo</button></p>
{:else if !itens}<Osso n={5} />
{:else if !itens.length}<p class="vazio">{vazio}</p>
{:else}
  <ol>{#each itens as p, i (p.id)}{@render linha(p, i)}{/each}</ol>
  {#if cursor}<button class="bt solto todo" disabled={buscando} onclick={() => busca(true)}>Ver antes disso</button>{/if}
{/if}

<style>
  ol {
    position: relative;
  }
  /* O fio que liga um passo ao outro: do mais novo ao mais velho. */
  ol::before {
    content: '';
    position: absolute;
    inset: 14px auto 14px 53px;
    width: 1.5px;
    background: var(--linha);
  }
  li {
    position: relative;
    display: grid;
    grid-template-columns: 42px 1fr auto;
    gap: 24px;
    align-items: center;
    min-height: 52px;
    padding: 8px 0;
  }
  li::before {
    content: '';
    position: absolute;
    left: 50px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    border: 1.5px solid var(--cor);
    background: var(--papel);
  }
  time {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }
  .oque {
    min-width: 0;
    line-height: 1.35;
  }
  b {
    display: block;
    font-weight: 550;
  }
  .mudou {
    display: block;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  small {
    color: var(--tinta-2);
  }
  .riscado b {
    color: var(--tinta-2);
    text-decoration: line-through;
    text-decoration-color: var(--linha-forte);
  }
  .riscado::before,
  .volta::before {
    border-color: var(--linha-forte);
  }
  .pequeno {
    min-height: 32px;
    padding: 0 11px;
    font-size: 13px;
  }
  .vazio {
    display: flex;
    gap: 10px;
    padding: 14px 0;
    color: var(--tinta-2);
  }
</style>
