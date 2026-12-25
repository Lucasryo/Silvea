<script lang="ts">
  import { onMount } from 'svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { visao } from '../agenda/visao.svelte';
  import Gota from '../pecas/Gota.svelte';
  import { clinicaNova } from './nova';

  /** A grade já está montada e ainda não tem ninguém: diz qual é o primeiro toque. Some no primeiro horário marcado. */
  let nova = $state(false);
  onMount(() => void clinicaNova().then((n) => (nova = n)));
  $effect(() => void (nova && visao.dias.some((d) => agenda.doDia(d).length) && (nova = false)));
</script>

{#if nova}<p class="sobe sem-papel" role="status"><i><Gota t={18} /></i>A sua agenda está pronta. Toque num horário vazio para marcar o primeiro.</p>{/if}

<style>
  p {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 11px 24px;
    background: var(--suave);
    font-weight: 500;
  }
  i {
    display: grid;
    flex: none;
    animation: chama 2.4s ease-in-out infinite;
  }
  @keyframes chama {
    50% {
      translate: 0 3px;
    }
  }
  @media (max-width: 900px) {
    p {
      margin-top: 10px;
      padding: 11px 14px;
      border-radius: var(--r);
    }
  }
</style>
