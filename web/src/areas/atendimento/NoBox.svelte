<script lang="ts">
  import type { Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import PopBox from '../internacao/PopBox.svelte';
  import PopInterna from '../internacao/PopInterna.svelte';
  import NaFolha from './NaFolha.svelte';
  import type { Vivo } from './vivo.svelte';

  /** Interna daqui, já com o animal da consulta. Internado, mostra os cuidados e a alta. */
  const { paciente, nome, leitura, vivo }: { paciente: string; nome: string; leitura: boolean; vivo: Vivo } = $props();
  let muda = $state.raw<Origem | null>(null);
  const b = $derived(vivo.box);
  const rele = (): void => vivo.le('internacao');
</script>

{#if !b}<Osso n={5} alto={40} />
{:else if b.x}
  <h2>{b.x.box}</h2>
  <NaFolha>{#key b.x.id}<PopBox x={b.x} onfecha={rele} onmudou={rele} onmuda={(de) => (muda = de)} />{/key}</NaFolha>
{:else if leitura}<p class="apoio">{nome} não está na internação.</p>
{:else}<h2>Internar {nome}</h2><NaFolha><PopInterna paciente={{ id: paciente, nome }} livres={b.livres} onfecha={() => {}} onpronto={rele} /></NaFolha>{/if}
{#if muda && b?.x}<PopInterna x={b.x} livres={b.livres} de={muda} onfecha={() => (muda = null)} onpronto={rele} />{/if}

<style>
  h2 {
    margin-bottom: 14px;
  }
</style>
