<script lang="ts">
  import { onMount } from 'svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import { oQueVale, parada, type Venda } from './venda';

  /** A porta está aberta e a compra não funciona: ninguém escolheu isso, e quem abre a Abertura precisa saber antes de mandar o link. */
  const f = new Fonte<Venda>(() => '/plataforma/venda');
  onMount(() => void f.olha());
  const l = $derived(f.v && parada(f.v, oQueVale(f.v)));
</script>

{#if l}<div class="aviso surge" role="status"><p><b>A compra pelo site está parada.</b> {l.t}. {l.s}</p><a class="bt" href="#venda">Ver o que falta</a></div>{/if}

<style>
  .aviso {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px 20px;
    margin: 18px 24px 0;
    padding: 12px 16px;
    border-radius: var(--r-g);
    background: var(--atencao-suave);
  }
  p {
    max-width: 76ch;
  }
  b {
    font-weight: 600;
  }
  @media (max-width: 760px) {
    .aviso {
      margin: 14px 16px 0;
    }
  }
</style>
