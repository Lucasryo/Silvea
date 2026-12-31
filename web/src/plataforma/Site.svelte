<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';

  /** O que o site anuncia. Os planos dele mudam em Planos e cupons, que é onde está o preço. */
  interface Props { aba: 'promocoes'; planos: Plano[]; dono: boolean }
  const { aba, planos, dono }: Props = $props();
</script>

<Faixa><Abas nome="Site" opcoes={[{ v: 'promocoes', t: 'Promoções' }]} valor={aba} onmuda={(x) => (location.hash = `site/${x}`)} naFaixa /></Faixa>
{#await import('./Banners.svelte') then { default: Banners }}<Banners {planos} {dono} />{/await}
