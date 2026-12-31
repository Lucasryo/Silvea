<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import type { Rascunho } from '../agenda/PopMarcar.svelte';
  import { busca as q, le, recado } from '../nucleo/api';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, hora, partes } from '../nucleo/tempo';
  import type { Dia, Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import { recente } from '../pecas/recente.svelte';

  /** As próximas vagas de verdade, prontas para tocar. Não é um exemplo: o que se marca aqui fica na agenda. */
  const { vazia, onfechou }: { /** Ninguém cadastrado ainda. */ vazia: boolean; onfechou: () => void } = $props();
  interface Vaga { profissional_id: Id; sala_id: Id | null; inicio: string }
  let prof = $state<Id>('');
  let vagas = $state.raw<Vaga[] | null>(null);
  let erro = $state('');
  let pop = $state.raw<{ r: Rascunho; de: Origem } | null>(null);
  const dele = $derived(prof || (agenda.profissionais[0]?.id ?? ''));
  const tipo = $derived(agenda.prof(dele)?.tipos[0]?.id ?? '');
  onMount(() => void agenda.recarrega());
  async function busca(p: Id, t: Id): Promise<void> {
    try {
      const r = await le<{ itens: Vaga[] }>(`/agenda/vagas${q({ profissional_id: p, tipo_id: t, de: sessao.hoje, dias: '14' })}`);
      if (p === dele) vagas = r.itens;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  $effect(() => {
    if (dele && tipo) void busca(dele, tipo);
  });
  const dias = $derived.by(() => {
    const m = new Map<Dia, { v: Vaga; min: number }[]>();
    for (const v of vagas ?? []) {
      const { dia, min } = partes(v.inicio, sessao.fuso);
      const l = m.get(dia) ?? [];
      if (l.length < 6) m.set(dia, [...l, { v, min }]);
    }
    return [...m].slice(0, 3);
  });
</script>

{#if agenda.pronta && !agenda.profissionais.length}
  <p class="nada">Falta alguém que atenda. <a href="/comecar/equipe" {@attach liga}>Pôr na agenda</a></p>
{:else}
  {#if agenda.profissionais.length > 1}<div class="linha quebra" role="group" aria-label="Com quem">{#each agenda.profissionais as p (p.id)}<button class="pilula" aria-pressed={p.id === dele} onclick={() => { prof = p.id; vagas = null; }}>{p.curto}</button>{/each}</div>{/if}
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca(dele, tipo)}>Tentar de novo</button></p>
  {:else if !vagas}<Osso n={3} alto={64} />
  {:else}
    {#each dias as [dia, l] (dia)}
      <section class="surge"><h3>{alta(diaFalado(dia, sessao.hoje))}</h3><div class="vagas">{#each l as x (x.v.inicio)}<button class="bt" onclick={(e) => (pop = { r: { paciente: recente.quem, profissional_id: x.v.profissional_id, dia, min: x.min, tipo_id: tipo, sala_id: x.v.sala_id, novo: vazia }, de: origemDe(e) })}>{hora(x.min)}</button>{/each}</div></section>
    {:else}<p class="nada">Nenhuma vaga nos próximos 14 dias. Confira os dias em que a clínica abre. <a href="/comecar/salas" {@attach liga}>Ver os horários</a></p>{/each}
  {/if}
{/if}
{#if pop}{const p = $derived(pop)}{#await import('../agenda/PopMarcar.svelte') then { default: PopMarcar }}<PopMarcar r={p.r} de={p.de} onsombra={() => {}} onfecha={() => { pop = null; onfechou(); }} />{/await}{/if}

<style>
  section {
    padding: 14px 0;
    border-top: 1px solid var(--linha);
  }
  .linha + section,
  section:first-child {
    border-top: 0;
  }
  h3 {
    margin-bottom: 8px;
    font-size: 14px;
  }
  .vagas {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(76px, 1fr));
    gap: 8px;
  }
  .nada {
    padding: 14px 0;
    color: var(--tinta-2);
  }
  a {
    color: var(--link);
    font-weight: 600;
  }
</style>
