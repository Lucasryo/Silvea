<script lang="ts">
  import { onMount } from 'svelte';
  import type { Registro } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Id, Lista } from '../nucleo/tipos';
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';

  /** Quem abriu o prontuário desta pessoa. Pergunta, não acusação. */
  const { id, nome, de, onfecha }: { id: Id; nome: string; de: Origem; onfecha: () => void } = $props();
  let v = $state.raw<Registro[] | null>(null);
  let erro = $state('');
  onMount(async () => {
    try {
      v = (await le<Lista<Registro>>(`/auditoria?alvo_id=${id}`)).itens.filter((r) => /leu|abriu/.test(r.acao));
    } catch (e) {
      erro = recado(e);
    }
  });
</script>

<Pop titulo="Quem abriu o prontuário" sub={nome} {de} largura={400} {onfecha}>
  {#snippet children()}
    {#if erro}<p class="erro" role="alert">{erro}</p>
    {:else if v?.length}<ul>{#each v as r, i (r.id)}<li class="sobe" style:--i={Math.min(i, 8)}><Rosto nome={r.usuario?.nome ?? 'Sistema'} /><span><b>{r.usuario?.nome ?? 'Sistema'}</b><small>{alta(diaFalado(partes(r.quando, sessao.fuso).dia, sessao.hoje))}, {horaDe(r.quando, sessao.fuso)}</small></span></li>{/each}</ul>
    {:else if v}<p class="apoio">Ninguém abriu ainda.</p>{:else}<p class="apoio">Buscando</p>{/if}
  {/snippet}
</Pop>

<style>
  ul {
    display: grid;
    gap: 12px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
</style>
