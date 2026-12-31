<script lang="ts">
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';

  /** Tudo o que o site mostra e se muda daqui: os planos, o que ele anuncia e quem responde pela Silvea. */
  interface Props { aba: 'planos' | 'promocoes' | 'dados'; planos: Plano[]; casas: ClinicaDaPlataforma[]; dono: boolean; onplano: (p: Plano) => void; onplanos: (l: Plano[]) => void }
  const { aba, planos, casas, dono, onplano, onplanos }: Props = $props();
</script>

<Faixa><Abas nome="Site" opcoes={[{ v: 'planos', t: 'Planos', ponto: planos.some((p) => p.no_site && p.preco <= 0) }, { v: 'promocoes', t: 'Promoções' }, { v: 'dados', t: 'Dados da Silvea' }]} valor={aba} onmuda={(x) => (location.hash = `site/${x}`)} naFaixa /></Faixa>
{#if aba === 'planos'}{#await import('./PlanosNoSite.svelte') then { default: PlanosNoSite }}<PlanosNoSite {planos} {casas} {onplano} {onplanos} />{/await}
{:else if aba === 'dados'}{#await import('./DadosDaSilvea.svelte') then { default: DadosDaSilvea }}<DadosDaSilvea {dono} />{/await}
{:else}{#await import('./Banners.svelte') then { default: Banners }}<Banners {planos} {dono} />{/await}{/if}
