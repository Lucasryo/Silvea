<script lang="ts">
  import { sessao } from '../../nucleo/sessao.svelte';
  import { partes } from '../../nucleo/tempo';
  import { faltaOuFaz } from '../tempo';
  import { grauDe, nomeDo, ordena, type Achado, type Opcao } from './regra';

  /** O que se marcou, com o combinado embaixo. Os resolvidos ficam depois, em cinza. */
  interface Props { itens: Achado[]; tipos: Opcao[]; onde?: (l: string) => string; passou: string; vazio: string; titulo: string; vez?: string | null; onolha?: (l: string | null) => void; onabre: (a: Achado, el: Element) => void }
  const { itens, tipos, onde, passou, vazio, titulo, vez = null, onolha = () => {}, onabre }: Props = $props();
  const todos = $derived(ordena(itens));
  const faz = (t: string): string => faltaOuFaz(partes(t, sessao.fuso).dia, sessao.hoje);
</script>

<section>
  <h2>{titulo}</h2>
  <ul>
    {#each todos as a (a.id)}{const foi = $derived(a.situacao !== 'aberto')}
      <li><button class={{ foi, vez: vez === a.lugar }} onpointerenter={() => onolha(a.lugar)} onpointerleave={() => onolha(null)} onclick={(e) => onabre(a, e.currentTarget)}>
        <i class="ponto" aria-hidden="true"></i>
        <span class="cresce"><b>{onde ? `${onde(a.lugar)}: ${nomeDo(a, tipos).toLowerCase()}` : nomeDo(a, tipos)}</b>{#if a.combinado}<small>{a.combinado}</small>{/if}</span>
        <span class="quando">{foi ? `${passou.toLowerCase()} ${faz(a.resolvido_em ?? a.quando)}` : [grauDe(a.grau), faz(a.quando)].filter(Boolean).join(', ')}</span>
      </button></li>
    {:else}<li class="apoio">{vazio}</li>{/each}
  </ul>
</section>

<style>
  h2 {
    margin-bottom: 4px;
    font-size: 15px;
  }
  li + li {
    border-top: 1px solid var(--linha);
  }
  button {
    display: flex;
    align-items: baseline;
    gap: 10px;
    width: 100%;
    min-height: 44px;
    padding: 9px 4px;
    border-radius: var(--r);
    text-align: left;
  }
  button:hover,
  .vez {
    background: var(--nevoa);
  }
  .ponto {
    flex: none;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--cor);
  }
  .foi .ponto {
    background: var(--linha-forte);
  }
  b {
    font-weight: 600;
  }
  .foi b {
    color: var(--tinta-2);
    font-weight: 400;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .quando {
    flex: none;
    max-width: 45%;
    color: var(--tinta-2);
    font-size: 12.5px;
    text-align: right;
  }
</style>
