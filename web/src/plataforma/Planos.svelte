<script lang="ts">
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { reais } from '../nucleo/dinheiro';
  import { plural } from '../nucleo/texto';
  import type { Origem } from '../pecas/lugar';
  import { cabem, paga, precoReal } from './dados';
  import PlanosNoSite from './PlanosNoSite.svelte';

  /** Os planos num lugar só: o preço, quem está em cada um, a ordem no site e quem está perto de não caber. */
  interface Props { planos: Plano[]; casas: ClinicaDaPlataforma[]; onplano: (p: Plano) => void; onplanos: (l: Plano[]) => void; criar: Origem | null; onfechou: () => void }
  const { planos, casas, onplano, onplanos, criar, onfechou }: Props = $props();
  const soma = (v: ClinicaDaPlataforma[]): number => v.reduce((t, c) => t + precoReal(c, planos), 0);
  const doPlano = $derived(planos.map((p) => { const suas = casas.filter((c) => c.plano.id === p.id && c.situacao !== 'encerrada'); return { p, suas, entra: soma(suas.filter(paga)), vem: suas.filter((c) => c.situacao === 'implantacao') }; }));
  const conta = (p: Plano): { t: string; s: string } => { const l = doPlano.find((x) => x.p.id === p.id)!; return { t: l.suas.length ? plural(l.suas.length, 'clínica', 'clínicas') : 'Ninguém ainda', s: l.entra ? `${reais(l.entra)} por mês` : l.vem.length ? `${l.vem.length} chegando` : '' }; };
  const mes = $derived(doPlano.reduce((t, l) => t + l.entra, 0));
  const vem = $derived(doPlano.reduce((t, l) => t + soma(l.vem), 0));
  const cheias = $derived(casas.map((c) => ({ c, ate: cabem(c, planos.find((p) => p.id === c.plano.id)?.usuarios_ate) ?? 0 })).filter((x) => x.ate > 1 && x.c.usuarios >= x.ate * 0.8 && x.c.situacao !== 'encerrada' && x.c.situacao !== 'suspensa'));
</script>

<div class="pagina-p pilha">
  <PlanosNoSite {planos} {casas} {onplano} {onplanos} {conta}>
    <p class="soma"><b>{reais(mes)} por mês</b> <span class="apoio">de quem já está ativo, com os valores combinados. {vem ? `Mais ${reais(vem)} por mês quando quem está chegando ficar ativo. ` : ''}É o contratado, não o que já foi pago.</span></p>
    {#if cheias.length}<p class="soma"><b>{plural(cheias.length, 'clínica está', 'clínicas estão')} perto do limite de pessoas.</b> <a href="#limites">Ver quem, e onde cabe</a></p>{/if}
  </PlanosNoSite>
</div>
{#if criar}{#await import('./PopPlano.svelte') then { default: PopPlano }}<PopPlano p={null} {planos} suas={[]} de={criar} onfecha={onfechou} {onplano} />{/await}{/if}

<style>
  b {
    font-weight: 600;
  }
  .soma {
    margin: 14px 0 0;
  }
  a {
    text-decoration: underline;
    text-decoration-color: var(--ambar);
    text-underline-offset: 3px;
  }
</style>
