<script lang="ts">
  import Osso from './Osso.svelte';
  import type { Fonte } from '../../nucleo/fonte.svelte';
  /** Enquanto não veio, os ossos; se falhou, por quê e como tentar de novo. */
  const { f, n = 6 }: { f: Pick<Fonte<unknown>, 'v' | 'erro' | 'olha'>; n?: number } = $props();
</script>

{#if f.erro}<p class="erro" role="alert">{f.v ? `Sem notícia nova: ${f.erro}` : f.erro} <button class="bt link" onclick={f.olha}>Tentar de novo</button></p>
{:else if !f.v}<Osso {n} />{/if}
