<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { ehErro, le, quandoPerderSessao, recado } from '../nucleo/api';
  import { temTrabalho } from '../nucleo/pecaVelha';
  import type { Lista } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import type { Eu } from './papel';
  import { soude } from './posso.svelte';

  /** A porta da equipe Silvea: outra sessão e outro papel no banco. Aqui só se decide se a pessoa entra; a casca e cada tela vêm depois. */
  let eu = $state.raw<Eu | null>(null);
  let estado = $state<'abre' | 'entra' | 'dentro'>('abre');
  let erro = $state('');
  let venceu = $state(false);
  let casas = $state.raw<ClinicaDaPlataforma[]>([]);
  let planos = $state.raw<Plano[]>([]);
  quandoPerderSessao(() => {
    if (estado !== 'dentro' || venceu) return;
    // Com algo escrito, a tela se cobre e pede a senha de novo: trocar de página levaria o texto embora.
    if (temTrabalho()) venceu = true;
    else estado = 'entra';
  });
  /** Todas as páginas: a tabela ordena por saúde e soma os planos, e metade da lista daria conta errada. */
  async function carrega(): Promise<void> {
    const todas: ClinicaDaPlataforma[] = [];
    let cursor: string | null = null;
    do {
      const r: Lista<ClinicaDaPlataforma> = await le(`/plataforma/clinicas${cursor ? `?cursor=${cursor}` : ''}`);
      todas.push(...r.itens);
      cursor = r.cursor ?? null;
    } while (cursor);
    casas = todas;
  }
  async function abre(): Promise<void> {
    erro = '';
    try {
      eu = await le<NonNullable<typeof eu>>('/plataforma/eu', { publica: true });
      soude(eu.papel);
      [planos] = await Promise.all([le<{ itens: Plano[] }>('/plataforma/planos').then((r) => r.itens), carrega()]);
      estado = 'dentro';
      venceu = false;
    } catch (e) {
      if (venceu) throw e;
      if (ehErro(e, 'sem_sessao')) estado = 'entra';
      else erro = recado(e);
    }
  }
  onMount(() => void abre());
</script>

{#if erro}<main class="meio"><h1>Não abriu</h1><p>{erro}</p><button class="bt tinta" onclick={abre}>Tentar de novo</button></main>
{:else if estado === 'entra'}{#await import('./Entra.svelte') then { default: Entra }}<Entra onentrou={abre} />{/await}
{:else if estado === 'dentro' && eu}{#await import('./Casca.svelte') then { default: Casca }}<Casca eu={eu!} bind:casas bind:planos recarrega={() => void carrega().catch(() => {})} />{/await}
  {#if venceu}{#await Promise.all([import('../pecas/Cobre.svelte'), import('./Entra.svelte')]) then [{ default: Cobre }, { default: Entra }]}<Cobre rotulo="Entre de novo"><Entra onentrou={abre} venceu={eu.email} /></Cobre>{/await}{/if}
{:else}<main class="meio"><Gota t={44} /></main>{/if}

<style>
  .meio {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 12px;
    min-height: 100dvh;
    padding: 20px;
    text-align: center;
  }
</style>
