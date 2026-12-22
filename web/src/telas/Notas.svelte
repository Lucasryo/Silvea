<script lang="ts">
  import { le } from '../nucleo/api';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Lista } from '../nucleo/tipos';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';

  /** Os dois papéis do dinheiro que entrou. Sem o módulo, a nota só aparece se já houver alguma. */
  let temAntiga = $state(false);
  const comNota = $derived(sessao.tem('nota_fiscal') || temAntiga);
  $effect(() => {
    if (!sessao.tem('nota_fiscal')) void le<Lista<unknown>>('/notas').then((l) => (temAntiga = l.itens.length > 0), () => {});
  });
  const ver = $derived(comNota && rota.parametros.get('ver') !== 'recibos' ? 'notas' : 'recibos');
</script>

<h1 class="so-leitor">{comNota ? 'Notas e recibos' : 'Recibos'}</h1>
{#if comNota}<Faixa><Abas nome="Papel" naFaixa opcoes={[{ v: 'notas', t: 'Notas' }, { v: 'recibos', t: 'Recibos' }]} valor={ver} onmuda={(v) => rota.vai(v === 'recibos' ? '/notas?ver=recibos' : '/notas')} /></Faixa>{/if}
<div class="pagina">
  {#if ver === 'notas'}{#await import('../notas/Notas.svelte')}<Osso n={6} />{:then { default: Notas }}<Notas />{/await}
  {:else}{#await import('../recibos/Recibos.svelte')}<Osso n={6} />{:then { default: Recibos }}<Recibos />{/await}{/if}
</div>
