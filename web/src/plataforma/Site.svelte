<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';

  /** O que o site anuncia e quem responde pela Silvea. Os planos dele mudam em Planos e cupons, que é onde está o preço. */
  interface Props { aba: 'promocoes' | 'dados'; planos: Plano[]; dono: boolean }
  const { aba, planos, dono }: Props = $props();
</script>

<Faixa><Abas nome="Site" opcoes={[{ v: 'promocoes', t: 'Promoções' }, { v: 'dados', t: 'Dados da Silvea' }]} valor={aba} onmuda={(x) => (location.hash = `site/${x}`)} naFaixa /></Faixa>
{#if aba === 'dados'}{#await import('./DadosDaSilvea.svelte') then { default: DadosDaSilvea }}<DadosDaSilvea {dono} />{/await}
{:else}{#await import('./Banners.svelte') then { default: Banners }}<Banners {planos} {dono} />{/await}{/if}
