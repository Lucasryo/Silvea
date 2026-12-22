<script lang="ts">
  import { sessao } from '../../nucleo/sessao.svelte';
  import Logo from '../Logo.svelte';
  /** O alto de toda folha que sai da impressora: a marca, o que é e de qual clínica. */
  const { titulo, sub = '' }: { titulo: string; sub?: string } = $props();
</script>

<header class="alto"><Logo t={20} /><p><b>{titulo}</b>{#if sub}<span>{sub}</span>{/if}</p><p class="de"><b>{sessao.clinica?.nome}</b></p></header>

<style>
  .alto {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: 16px;
    padding-bottom: 12px;
    border-bottom: 1.5px solid var(--tinta);
  }
  p + p {
    text-align: right;
  }
  p:first-of-type {
    padding-left: 16px;
    border-left: 1px solid var(--linha-forte);
  }
  b {
    display: block;
    font-weight: 600;
  }
  span {
    color: var(--tinta-2);
    font-size: 0.92em;
  }
  @media (max-width: 620px) {
    .alto {
      grid-template-columns: auto 1fr;
    }
    .de {
      display: none;
    }
  }
</style>
