<script lang="ts">
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, idadeDe } from '../nucleo/tempo';
  import { telefone } from '../pacientes/telefone';
  import { mesmo, type Parecida } from './parecida';
  import Rosto from './Rosto.svelte';

  /** Antes de nascer uma ficha igual a outra: a que já existe aparece, e quem decide é a pessoa. */
  interface Props { itens: Parecida[]; indo: boolean; erro: string; onusa: (p: Parecida) => void; onoutra: () => void; onvolta: () => void }
  const { itens, indo, erro, onusa, onoutra, onvolta }: Props = $props();
  const nome = (p: Parecida): string => p.nome_social ?? p.nome;
  const comCpf = $derived(itens.some((p) => p.por.includes('cpf')));
  let titulo = $state<HTMLElement>();
  $effect(() => titulo?.focus());
</script>

<section class="pilha sobe" aria-label="É a mesma pessoa?">
  <div><h3 tabindex="-1" bind:this={titulo}>É a mesma pessoa?</h3><p class="apoio">{itens.length === 1 ? 'A clínica já tem uma ficha parecida.' : `A clínica já tem ${itens.length} fichas parecidas.`}</p></div>
  <ul>
    {#each itens as p, i (p.id)}
      <li class="sobe" style:--i={i}>
        <Rosto nome={nome(p)} />
        <div class="cresce">
          <b>{nome(p)}</b>
          <small>{[idadeDe(p, sessao.hoje), p.nascimento && `nascimento ${diaCheio(p.nascimento)}`].filter(Boolean).join(', ')}</small>
          <small>{[p.telefone && telefone(p.telefone), p.convenio ?? 'particular'].filter(Boolean).join(', ')}</small>
          {#if p.por.length}<em>{mesmo(p.por)}</em>{/if}
        </div>
        <button type="button" class={['bt', { tinta: i === 0 }]} disabled={indo} aria-label="É esta: usar a ficha de {nome(p)}" onclick={() => onusa(p)}>É esta</button>
      </li>
    {/each}
  </ul>
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  <div class="linha quebra">
    <button type="button" class="bt cresce" disabled={indo} onclick={onvolta}>Corrigir os dados</button>
    {#if comCpf}<p class="apoio cresce">Com o mesmo CPF não nasce outra ficha. Se é outra pessoa, corrija o número.</p>
    {:else}<button type="button" class="bt cresce" disabled={indo} onclick={onoutra}>{#if indo}<span class="girando"></span>{/if}É outra pessoa, criar a ficha</button>{/if}
  </div>
</section>

<style>
  h3 {
    outline: none;
    font-size: 16px;
    font-weight: 600;
  }
  ul {
    display: grid;
    gap: 8px;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 12px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
  }
  li div {
    display: grid;
    gap: 1px;
    min-width: 150px;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  em {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-style: normal;
    font-weight: 550;
  }
</style>
