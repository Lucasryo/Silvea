<script lang="ts">
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import PopCompras from '../nutricao/PopCompras.svelte';
  import { primeiro } from '../../nucleo/texto';
  import NaFolha from './NaFolha.svelte';
  import type { Vivo } from './vivo.svelte';

  /** O que a pessoa leva: a lista de compras na tela, e o plano no papel ou no celular. */
  const { nome, vivo, onplano }: { nome: string; vivo: Vivo; onplano: () => void } = $props();
  const p = $derived(vivo.planos?.find((x) => x.situacao === 'valendo') ?? vivo.plano);
  let pop = $state.raw<{ q: 'papel' | 'celular'; de: Origem } | null>(null);
  const fecha = (): void => void (pop = null);
</script>

{#if !vivo.planos}<Osso n={6} alto={34} />
{:else if !p}<div class="vazia"><h2>Ainda não há plano para levar</h2><p class="apoio">A lista de compras, o papel e o celular saem do plano alimentar.</p><button class="bt tinta" onclick={onplano}>Montar o plano</button></div>
{:else}
  <header class="linha larga quebra">
    <div><h2>{p.nome}</h2>{#if p.situacao !== 'valendo'}<p class="falta">Este plano ainda não está valendo. {primeiro(nome)} só vê no celular depois disso. <button class="bt link" onclick={onplano}>Abrir o plano</button></p>{/if}</div>
    <div class="linha quebra"><button class="bt" onclick={(e) => (pop = { q: 'papel', de: origemDe(e) })}>Papel</button>{#if p.situacao === 'valendo'}<button class="bt tinta" onclick={(e) => (pop = { q: 'celular', de: origemDe(e) })}>No celular de {primeiro(nome)}</button>{/if}</div>
  </header>
  <h3>Lista de compras</h3>
  <NaFolha>{#key `${p.id}/${p.versao}`}<PopCompras id={p.id} nome={p.nome} onfecha={() => {}} />{/key}</NaFolha>
{/if}
{#if pop && p}{const de = $derived(pop.de)}
  {#if pop.q === 'papel'}{#await import('../../papel/VerPapel.svelte') then { default: P }}<P titulo={p.nome} sub={nome} folhas={[{ nome: 'Plano', caminho: `/planos-alimentares/${p.id}/papel` }]} {de} onfecha={fecha} />{/await}
  {:else}{#await import('../../pecas/PopLink.svelte') then { default: P }}<P assunto="plano_alimentar" id={p.id} {nome} {de} onfecha={fecha} />{/await}{/if}
{/if}

<style>
  h3 {
    margin: 18px 0 10px;
  }
  .falta {
    margin-top: 4px;
    color: var(--atencao);
    font-size: 13px;
  }
  .vazia {
    display: grid;
    justify-items: start;
    gap: 8px;
  }
</style>
