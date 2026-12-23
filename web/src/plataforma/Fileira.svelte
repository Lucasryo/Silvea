<script lang="ts">
  import { contaMapa, dizMapa } from './recursos';
  /** Uma gota por clínica: cheia usa, vazia pode e não usa, traço está fora. Muita clínica vira uma faixa. */
  const { mapa, nomes, grande = false }: { mapa: string; nomes?: string[]; grande?: boolean } = $props();
  const CABEM = $derived(grande ? 80 : 24);
  const ordem = 'upf';
  const gotas = $derived([...mapa].map((l, i) => ({ l, i, n: nomes?.[i] ?? '' })).filter((g) => g.l !== 'x').sort((a, b) => (grande ? 0 : ordem.indexOf(a.l) - ordem.indexOf(b.l))));
  const n = $derived(contaMapa(mapa));
  /** Clínica de outra profissão não conta: a ela o recurso nem se oferece. */
  const total = $derived(n.usam + n.podem + n.fora);
</script>

<span class={['fileira', { grande }]} role="img" aria-label={dizMapa(mapa)}>
  {#if total <= CABEM}{#each gotas as g (g.i)}<i class={g.l} title={g.n || undefined}></i>{/each}
  {:else}<span class="faixa" style:--u="{(n.usam / total) * 100}%" style:--p="{((n.usam + n.podem) / total) * 100}%"></span>{/if}
</span>

<style>
  .fileira {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 5px;
    min-height: 14px;
    vertical-align: middle;
  }
  /* A gota da marca: um canto em ponta, girado para cima. */
  i {
    width: 9px;
    height: 9px;
    border-radius: 0 50% 50%;
    rotate: 45deg;
    transition:
      background 220ms var(--curva),
      box-shadow 220ms var(--curva),
      scale 220ms var(--curva);
  }
  .grande {
    gap: 9px;
  }
  .grande i {
    width: 14px;
    height: 14px;
  }
  .u {
    background: var(--cor);
    box-shadow: inset 0 0 0 1px var(--cor-funda);
  }
  .p {
    box-shadow: inset 0 0 0 1.5px var(--tinta-3);
  }
  .f {
    background: linear-gradient(var(--tinta-3), var(--tinta-3)) center / 100% 1.5px no-repeat;
    border-radius: 0;
    rotate: 0deg;
    opacity: 0.55;
  }
  .faixa {
    width: 150px;
    height: 7px;
    border-radius: 4px;
    background: linear-gradient(90deg, var(--cor) var(--u), var(--linha-forte) var(--u) var(--p), var(--bandeja) var(--p));
    box-shadow: inset 0 0 0 1px var(--linha-forte);
  }
  .grande .faixa {
    width: 100%;
    height: 10px;
  }
</style>
