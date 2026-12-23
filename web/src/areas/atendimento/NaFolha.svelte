<script lang="ts">
  import { setContext, type Snippet } from 'svelte';

  /** O que estiver aqui dentro mora na página: a peça que em outro lugar abre por cima vira parte da consulta. */
  const { children }: { children: Snippet } = $props();
  setContext('na-folha', true);
</script>

{@render children()}
