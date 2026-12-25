<script lang="ts">
  import { le } from '../nucleo/api';
  import type { Balcao } from '../pix/chave';
  import Gota from '../pecas/Gota.svelte';
  import Mao from './Mao.svelte';
  import { pedindo } from './estado.svelte';

  /** O que fica por cima do sistema depois do pedido: a mão, o que ainda falta da frase e as janelas sem tela própria. */
  const { oncontinua }: { oncontinua: () => void } = $props();
  const x = $derived(pedindo.resto[0]);
  function continua(): void {
    pedindo.volta = pedindo.resto;
    pedindo.resto = [];
    oncontinua();
  }
</script>

{#if pedindo.mao}{#key pedindo.mao}<Mao diz={pedindo.mao.diz} onfim={() => (pedindo.mao = null)} />{/key}{/if}
{#if x && !pedindo.mao}
  <div class="resto sem-papel" role="status">
    <Gota t={18} /><span class="cresce corta">Você também pediu: <b>{x.r.titulo(x).toLowerCase()}</b>{#if pedindo.resto.length > 1}{` e mais ${pedindo.resto.length - 1}`}{/if}</span>
    <button class="bt tinta" onclick={continua}>Continuar</button><button class="bt solto" onclick={() => (pedindo.resto = [])}>Deixar</button>
  </div>
{/if}
{#if pedindo.receber}{const r = $derived(pedindo.receber)}{#await import('../pix/PopReceber.svelte') then { default: PopReceber }}
  <PopReceber compromisso={r.compromisso} b={r.b} de={{ x: innerWidth / 2, y: innerHeight / 3, w: 0, h: 0 }} inicial={{ valor: r.valor, forma: r.forma }} onfecha={() => (pedindo.receber = null)}
    onmudou={() => void le<Balcao>(`/balcao/${r.compromisso}`).then((b) => pedindo.receber && (pedindo.receber = { ...pedindo.receber, b }), () => {})} />{/await}{/if}
{#if pedindo.papel}{const p = $derived(pedindo.papel)}{#await import('../agenda/PopPapel.svelte') then { default: PopPapel }}<PopPapel de={undefined} inicial={p} onfecha={() => (pedindo.papel = null)} />{/await}{/if}

<style>
  .resto {
    position: fixed;
    z-index: 30;
    right: 0;
    bottom: calc(18px + env(safe-area-inset-bottom));
    left: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    width: min(560px, calc(100vw - 24px));
    margin: 0 auto;
    padding: 9px 9px 9px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra-alta);
    animation: sobe 0.3s var(--curva);
    transition: bottom 0.3s var(--curva);
  }
  @keyframes sobe {
    from { opacity: 0; transform: translateY(12px); }
  }
  /* O aviso com Desfazer usa o mesmo pé: enquanto ele está lá, esta faixa sobe. */
  :global(body:has(.recado .faixa)) .resto { bottom: calc(80px + env(safe-area-inset-bottom)); }
  @media (max-width: 900px) {
    .resto { bottom: calc(74px + env(safe-area-inset-bottom)); }
    :global(body:has(.recado .faixa)) .resto { bottom: calc(130px + env(safe-area-inset-bottom)); }
  }
  @media (prefers-reduced-motion: reduce) {
    .resto { animation: none; }
  }
</style>
