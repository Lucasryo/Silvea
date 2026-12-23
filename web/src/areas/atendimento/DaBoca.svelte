<script lang="ts">
  import { untrack } from 'svelte';
  import Boca from '../../arcada/Boca.svelte';
  import { Arcada } from '../../arcada/estado.svelte';
  import { le, recado } from '../../nucleo/api';
  import type { ArcadaApi, Paciente } from '../../nucleo/tipos';

  /** A boca em 3D e o plano por visita, sem sair da consulta. */
  const { paciente, onmudou }: { paciente: string; onmudou: (b: Pick<ArcadaApi, 'dentes' | 'plano'>) => void } = $props();
  let tudo = $state.raw<{ a: Arcada; p: Paciente } | null>(null);
  let erro = $state('');
  function busca(): void {
    erro = '';
    Promise.all([le<ArcadaApi>(`/pacientes/${paciente}/arcada`), le<Paciente>(`/pacientes/${paciente}`)]).then(([a, p]) => (tudo = { a: new Arcada(paciente, a), p }), (e: unknown) => (erro = recado(e)));
  }
  busca();
  // O resumo ao lado do texto e a frase da aba andam junto com o que se marca aqui.
  $effect(() => {
    if (!tudo) return;
    const { dentes, plano } = tudo.a;
    untrack(() => onmudou({ dentes, plano }));
  });
</script>

{#if tudo}<Boca a={tudo.a} p={tudo.p} folha ontroca={() => {}} />
{:else if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>
{:else}<p class="apoio surge" role="status">Abrindo a boca</p>{/if}
