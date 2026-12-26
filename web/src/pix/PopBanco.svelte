<script lang="ts">
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Banco from './Banco.svelte';
  const { de, onfecha, onmudou }: { de: Origem; onfecha: () => void; onmudou: () => void } = $props();
</script>

<Pop capa="recebe" titulo="Pix que se confirma sozinho" sub="O banco da clínica avisa, e a conta fecha na hora" {de} largura={480} {onfecha}>
  {#snippet children()}<div class="pilha"><Banco {onmudou} /></div>{/snippet}
</Pop>

<style>
  .pilha {
    gap: 18px;
  }
</style>
