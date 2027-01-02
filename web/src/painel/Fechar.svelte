<script lang="ts">
  import { agenda } from '../agenda/estado.svelte';
  import { espera } from '../agenda/grade';
  import { sessao } from '../nucleo/sessao.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';

  /** Só aparece quando o dia está acabando: ninguém mais por vir, ou já passou das cinco. */
  const { onabre }: { onabre: (de: Origem) => void } = $props();
  const hoje = $derived(agenda.doDia(sessao.hoje));
  const tarde = $derived(sessao.minuto >= 1020 || (hoje.length > 0 && sessao.minuto > 720 && !hoje.some(espera)));
</script>

{#if tarde}
  <button class="cartao sobe" onclick={(e) => onabre(origemDe(e.currentTarget))}>
    <span class="cresce"><b>Fechar o dia</b><small>O que ficou em aberto, a gaveta e quem vem amanhã</small></span>
  </button>
{/if}

<style>
  button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 58px;
    padding: 8px 16px;
    text-align: left;
  }
  button > :global(svg) {
    color: var(--tinta-3);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 13px;
    color: var(--tinta-2);
  }
</style>
