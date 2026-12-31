<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { pessoasDoDia } from '../agenda/deHoje';
  import { sessao } from '../nucleo/sessao.svelte';
  import { horaDe } from '../nucleo/tempo';
  import Rosto from './Rosto.svelte';

  /** Embaixo da busca, quem veio hoje: quase sempre é para uma delas, e um toque escolhe. */
  const { onescolhe, limite = 4 }: { onescolhe: (p: { id: string; nome: string }) => void; limite?: number } = $props();
  const v = $derived(pessoasDoDia(agenda.doDia(sessao.hoje), sessao.eu?.usuario.profissional_id, limite));
</script>

{#if v.length}
  <div role="group" aria-label="De hoje">
    {#each v as c, i (c.id)}<button type="button" class="linha sobe" style:--i={i} onclick={() => onescolhe({ id: c.paciente.id, nome: c.paciente.nome })}><Rosto nome={c.paciente.nome} t={30} /><span class="cresce corta">{c.paciente.nome}</span><small>{c.situacao === 'atendimento' ? 'Agora' : horaDe(c.inicio, sessao.fuso)}</small></button>{/each}
  </div>
{/if}

<style>
  div {
    display: grid;
    margin: 4px -8px;
  }
  button {
    min-height: max(42px, var(--alvo));
    padding: 4px 8px;
    border-radius: var(--r);
    text-align: left;
  }
  button:hover {
    background: var(--nevoa);
  }
  small {
    color: var(--tinta-2);
  }
</style>
