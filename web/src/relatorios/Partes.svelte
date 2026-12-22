<script lang="ts">
  import { rota } from '../nucleo/rota.svelte';
  import Abas from '../pecas/novas/Abas.svelte';
  import { PARTES, parteDe } from './partes';
  /** O dia, os relatórios e a opinião, na faixa de cada parte. */
</script>

{#if PARTES().length > 1}<Abas naFaixa nome="Parte da tela" opcoes={PARTES()} valor={parteDe(rota.pedacos[1], rota.parametros.has('de'))} onmuda={(v) => rota.vai(`/relatorios/${v}`)} />{/if}
