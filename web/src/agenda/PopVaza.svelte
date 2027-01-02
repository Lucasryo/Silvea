<script lang="ts">
  import type { Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Vaza from './Vaza.svelte';
  const { de, onfecha }: { de: Origem | undefined; onfecha: () => void } = $props();
</script>

<Pop capa="grafico" titulo="Horários que ficam vazios" sub="Toque numa hora para ver a conta e quem pode vir nela." {de} tipo="centro" largura={860} {onfecha}>
  {#snippet children()}<Vaza />{/snippet}
</Pop>
