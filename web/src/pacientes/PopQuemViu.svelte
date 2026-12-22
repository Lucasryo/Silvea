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
  let cursor = $state<string | null>(null);
  let indo = $state(false);
  async function busca(): Promise<void> {
    indo = true;
    try {
      const l = await le<Lista<Registro>>(`/auditoria?alvo_id=${id}&acao=leu_prontuario${cursor ? `&cursor=${cursor}` : ''}`);
      v = [...(v ?? []), ...l.itens];
      cursor = l.cursor ?? null;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  onMount(() => void busca());
</script>

<Pop titulo="Quem abriu o prontuário" sub={nome} {de} largura={400} {onfecha}>
  {#snippet children()}
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    {#if v?.length}<ul>{#each v as r, i (r.id)}<li class="sobe" style:--i={Math.min(i, 8)}><Rosto nome={r.usuario?.nome ?? 'Sistema'} /><span><b>{r.usuario?.nome ?? 'Sistema'}</b><small>{alta(diaFalado(partes(r.quando, sessao.fuso).dia, sessao.hoje))}, {horaDe(r.quando, sessao.fuso)}</small></span></li>{/each}</ul>
      {#if cursor}<button class="bt todo mais" disabled={indo} onclick={busca}>{indo ? 'Buscando' : 'Ver mais cedo'}</button>{/if}
    {:else if v}<p class="apoio">Ninguém abriu ainda.</p>{:else if !erro}<p class="apoio">Buscando</p>{/if}
  {/snippet}
</Pop>

<style>
  .mais {
    margin-top: 16px;
  }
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
