<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { pal } from '../areas/palavras.svelte';
  import type { Aberta } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, somaDias } from '../nucleo/tempo';
  import type { AgendaResposta, Bloqueio } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import type { Atende } from '../primeiro/passos';
  import Grupo from './Grupo.svelte';
  import Item from './Item.svelte';
  import PopFolga from './PopFolga.svelte';
  import PopTurno from './PopTurno.svelte';
  import { diasFechados, fraseDoTurno, segueAClinica } from './turno';

  /** O horário de cada pessoa que atende, e os dias em que ela não está. */
  const { clinica, onmudou }: { clinica: Aberta[]; onmudou: () => void } = $props();
  let v = $state.raw<Atende[] | null>(null);
  let folgas = $state.raw<{ b: Bloqueio; dias: string }[]>([]);
  let pop = $state.raw<{ a: Atende; de: Origem } | null>(null);
  let folga = $state.raw<Origem | null>(null);
  const podeFechar = $derived(sessao.pode('EditarAgenda') && sessao.pode('VerAgenda'));
  /** Quem chama de fora avisa que o horário da clínica levou gente junto. */
  export async function busca(): Promise<void> {
    try {
      v = (await le<{ itens: Atende[] }>('/profissionais')).itens.filter((x) => x.ativo);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  async function buscaFolgas(): Promise<void> {
    if (!podeFechar) return;
    const r = await le<AgendaResposta>(`/agenda?de=${sessao.hoje}&ate=${somaDias(sessao.hoje, 41)}`).catch(() => null);
    if (r) folgas = r.bloqueios.flatMap((b) => { const dias = b.profissional_id && diasFechados(b, sessao.fuso); return dias ? [{ b, dias }] : []; }).sort((x, y) => (x.b.inicio < y.b.inicio ? -1 : 1));
  }
  onMount(() => {
    void busca();
    void buscaFolgas();
  });
  $effect(() => {
    if (v?.length && podeFechar && rota.parametros.get('faz') === 'folga') untrack(() => { rota.colhe('faz'); folga = origemDe(null); });
  });
  const nome = (id: string | null): string => v?.find((x) => x.id === id)?.nome ?? '';
  async function reabre(b: Bloqueio): Promise<void> {
    agenda.bloqueios.set(b.id, b);
    await agenda.abreHorario(b.id);
    await buscaFolgas();
  }
</script>

{#if v?.length}
  <Grupo id="atende" titulo={pal.sozinho ? 'Quando você atende' : 'Quando cada pessoa atende'}>
    {#snippet acao()}{#if podeFechar}<button class="bt solto" onclick={(e) => (folga = origemDe(e))}>Férias ou folga</button>{/if}{/snippet}
    {#each v as a (a.id)}
      <Item nome={pal.sozinho ? 'O seu horário' : a.nome} diz={fraseDoTurno(a.expediente)} onabre={(e) => (pop = { a, de: origemDe(e) })}>{#if !pal.sozinho && !segueAClinica(a.expediente, clinica)}<span class="etiqueta">Horário próprio</span>{/if}</Item>
    {/each}
    {#each folgas as f (f.b.id)}<Item nome="{f.b.motivo}{pal.sozinho ? '' : `, ${nome(f.b.profissional_id)}`}" diz={alta(f.dias)}><button class="bt solto" aria-label="Abrir a agenda {f.dias}" onclick={() => reabre(f.b)}>Abrir</button></Item>{/each}
  </Grupo>
{/if}

{#if pop}<PopTurno a={pop.a} de={pop.de} onfecha={() => (pop = null)} onpronto={(n) => { v = v!.map((x) => (x.id === n.id ? n : x)); if (pal.sozinho) onmudou(); }} />{/if}
{#if folga}<PopFolga quem={v!} de={folga} onfecha={() => (folga = null)} onpronto={buscaFolgas} />{/if}
