<script lang="ts">
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio } from '../../nucleo/tempo';
  import { escreve } from '../numero';
  import { ate, faltaOuFaz } from '../tempo';
  import type { Dose, Prevencao } from '../tipos';
  import { carteira, type Dado } from './regra';

  /** Uma linha do tempo só: em cima o que vence, do mais perto ao mais longe; o hoje no meio; embaixo o que já foi dado. */
  interface Props { doses: Dose[]; prevencoes: Prevencao[]; edita: boolean; onoutra: (x: Dado) => void; ontira: (x: Dado) => void }
  const { doses, prevencoes, edita, onoutra, ontira }: Props = $props();
  const c = $derived(carteira(doses, prevencoes));
  const mais = (x: Dado): string =>
    (x.q === 'vacina'
      ? [x.d.dose?.toLowerCase(), x.d.fora ? 'tomada em outro lugar' : '', x.d.lote && `lote ${x.d.lote}`, x.d.fabricante, x.d.por && !x.d.fora && `por ${x.d.por}`]
      : [x.d.peso_kg && `${escreve(x.d.peso_kg)} kg`, x.d.em_casa ? `o tutor deu em casa${x.d.por ? `, anotado por ${x.d.por}` : ''}` : x.d.por && `por ${x.d.por}`]
    ).filter(Boolean).join(', ');
  const tira = (x: Dado): boolean => edita && (x.q === 'vacina' ? x.em === sessao.hoje : x.d.pode_apagar);
</script>

<ol>
  {#each c.vence as x, i (x.id)}{const tarde = $derived(x.proxima! < sessao.hoje)}
    <li class={['sobe', 'vem', { tarde }]} style:--i={i}>
      <span class="q"><b>{ate(x.proxima!, sessao.hoje)}</b><small>{diaCheio(x.proxima!)}</small></span>
      <span class="n"><b>{x.nome}</b><small>a última foi {faltaOuFaz(x.em, sessao.hoje)}</small></span>
      {#if edita}<button class="bt" aria-label="Dar de novo: {x.nome}" onclick={() => onoutra(x)}>Dar de novo</button>{/if}
    </li>
  {:else}<li class="nada"><span class="q"></span><span class="n apoio">Nada marcado para vencer.</span></li>{/each}
  <li class="hoje" aria-label="Hoje, {diaCheio(sessao.hoje)}"><span class="q">Hoje</span></li>
  {#each c.dados as x, i (x.id)}
    <li class="sobe foi" style:--i={i + c.vence.length}>
      <span class="q">{diaCheio(x.em)}</span>
      <span class="n">{x.nome}{#if mais(x)}<small>{mais(x)}</small>{/if}</span>
      {#if tira(x)}<button class="bt solto" aria-label="Tirar da carteira: {x.nome}, {diaCheio(x.em)}" onclick={() => ontira(x)}>Tirar</button>{/if}
    </li>
  {/each}
</ol>

<style>
  li {
    position: relative;
    display: grid;
    grid-template-columns: 116px minmax(0, 1fr) auto;
    gap: 0 26px;
    align-items: center;
    padding: 9px 0;
  }
  /* O fio que passa por tudo, com uma conta em cada coisa. */
  li::before,
  li::after {
    content: '';
    position: absolute;
    left: 128px;
  }
  li::before {
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--linha-forte);
  }
  li:first-child::before {
    top: 50%;
  }
  li:last-child::before {
    bottom: 50%;
  }
  li::after {
    top: calc(50% - 4.5px);
    width: 9px;
    height: 9px;
    margin-left: -4px;
    border: 1.5px solid var(--tinta-3);
    border-radius: 50%;
    background: var(--papel);
  }
  .foi::after {
    border-color: var(--linha-forte);
    background: var(--linha-forte);
  }
  .nada::after {
    display: none;
  }
  .tarde::after {
    border-color: var(--atencao);
    background: var(--atencao);
  }
  .hoje {
    padding: 12px 0;
    color: var(--tinta);
    font-weight: 600;
  }
  .hoje::after {
    top: 50%;
    right: 0;
    width: auto;
    height: 2px;
    border: 0;
    border-radius: 2px;
    background: var(--cor);
  }
  .q {
    text-align: right;
  }
  .foi .q {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .vem .q b {
    font-size: 13px;
  }
  b {
    font-weight: 600;
  }
  .tarde .q {
    color: var(--atencao);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  @media (max-width: 480px) {
    li {
      grid-template-columns: 92px minmax(0, 1fr) auto;
      gap: 0 20px;
    }
    li::before,
    li::after {
      left: 102px;
    }
  }
  @media (max-width: 360px) {
    li {
      grid-template-columns: 92px minmax(0, 1fr);
    }
    li > :global(.bt) {
      grid-column: 2;
      justify-self: start;
      margin-top: 6px;
    }
    li > :global(.bt.solto) {
      margin: 0 0 0 -10px;
    }
  }
</style>
