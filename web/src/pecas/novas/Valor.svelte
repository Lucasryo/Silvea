<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { prefersReducedMotion } from 'svelte/motion';
  import { reais } from '../../nucleo/dinheiro';
  import type { Centavos } from '../../nucleo/tipos';
  /** Dinheiro grande. Quando muda, só os algarismos que mudaram deslizam, para cima se cresceu. */
  const { v, esconde = false }: { v: Centavos; esconde?: boolean } = $props();
  const texto = $derived(esconde ? '\u2022\u2022\u2022' : reais(Math.abs(v)).replace(/^R\$\s*/, ''));
  let pronto = false;
  let antes = 0;
  onMount(() => {
    antes = v;
    void tick().then(() => (pronto = true));
  });
  let sobe = 1;
  $effect.pre(() => {
    sobe = v >= antes ? 1 : -1;
    antes = v;
  });
  const desliza = (n: HTMLElement): void => {
    if (pronto && !prefersReducedMotion.current) n.animate([{ transform: `translateY(${sobe * 60}%)`, opacity: 0 }, { transform: 'none', opacity: 1 }], { duration: 360, easing: 'cubic-bezier(.22,1,.36,1)' });
  };
</script>

<span class="valor"><span class="so-leitor">{esconde ? 'Valor escondido' : `${v < 0 ? 'menos ' : ''}${reais(Math.abs(v))}`}</span><span aria-hidden="true"><small>{v < 0 ? '\u2212 ' : ''}R$</small> {#each texto as c, i (texto.length - i)}{#key c}<i {@attach desliza}>{c}</i>{/key}{/each}</span></span>

<style>
  .valor {
    white-space: nowrap;
  }
  i {
    display: inline-block;
    font-style: normal;
  }
</style>
