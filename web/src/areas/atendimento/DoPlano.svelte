<script lang="ts">
  import Osso from '../../pecas/novas/Osso.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Mesa from '../nutricao/Mesa.svelte';
  import PopNovo from '../nutricao/PopNovo.svelte';
  import NaFolha from './NaFolha.svelte';
  import type { Vivo } from './vivo.svelte';

  /** O plano alimentar montado aqui mesmo. Sem nenhum, a folha pergunta por onde começar. */
  const { paciente, nome, vivo }: { paciente: string; nome: string; vivo: Vivo } = $props();
  let qual = $state('');
  let outros = $state.raw<Origem | null>(null);
  const id = $derived(qual || vivo.plano?.id);
  function abre(x: string): void {
    qual = x;
    outros = null;
    vivo.le('plano');
  }
</script>

{#if id}{#key id}<Mesa {id} folha={{ onabre: abre, onoutros: (e) => (outros = origemDe(e)), onmudou: () => vivo.le('plano') }} />{/key}
{:else if !vivo.planos}<Osso n={6} alto={44} />
{:else}<div class="estreito"><h2>Por onde começar</h2><NaFolha><PopNovo {paciente} {nome} onfecha={() => {}} onabre={abre} /></NaFolha></div>{/if}
{#if outros}<PopNovo {paciente} {nome} de={outros} onfecha={() => (outros = null)} onabre={abre} />{/if}

<style>
  .estreito {
    display: grid;
    gap: 12px;
    max-width: 480px;
  }
</style>
