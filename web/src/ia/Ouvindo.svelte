<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { fly } from 'svelte/transition';
  import { rota } from '../nucleo/rota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import type { OGravador } from './gravador.svelte';
  import { relogio } from './rascunho';

  /** O sinal de que há alguém ouvindo. Fica por cima de qualquer tela, sem se esconder, até terminar. */
  const { g }: { g: OGravador } = $props();
  let certeza = $state(false);
  const calmo = matchMedia('(prefers-reduced-motion: reduce)').matches;
</script>

<section class={['ouvindo', { pausada: g.pausada }]} aria-label="Ouvindo a {pal.ato} de {g.nome}" transition:fly={{ y: -24, duration: calmo ? 0 : 280 }}>
  <span class="gota" style:--n={g.nivel} aria-hidden="true"></span>
  <button class="fala cresce" title="Voltar para o atendimento" onclick={() => rota.vai(`/atendimento/${g.atendimento}`)}>
    <b>{g.terminando ? 'Terminando de escrever' : g.pausada ? 'Em pausa' : `Ouvindo ${g.nome}`} <span class="tempo">{relogio(g.tempo)}</span></b>
    <small class="corta" aria-live="off">{g.falta > 2 ? 'A internet está lenta. O som espera aqui' : g.ultima || 'O que for dito aparece aqui'}</small>
  </button>
  {#if certeza}
    <button class="bt ruim" onclick={() => void g.apaga()}>Apagar tudo</button><button class="bt" onclick={() => (certeza = false)}>Continuar</button>
  {:else if !g.terminando}
    <button class="bt so" aria-label={g.pausada ? 'Voltar a ouvir' : 'Pausar'} title={g.pausada ? 'Voltar a ouvir' : 'Pausar'} onclick={() => g.pausa()}>{#if g.pausada}<Icone nome="toca" />{:else}<span class="barras" aria-hidden="true"></span>{/if}</button>
    <button class="bt so" aria-label="Apagar a conversa" title="O {pal.dono} mudou de ideia" onclick={() => (certeza = true)}><Icone nome="lixo" /></button>
    <button class="bt tinta" onclick={() => void g.termina()}>Terminar</button>
  {/if}
</section>

<style>
  .ouvindo {
    position: fixed;
    z-index: 40;
    top: 10px;
    left: calc(50% + 116px);
    translate: -50% 0;
    display: flex;
    align-items: center;
    gap: 8px;
    width: min(500px, calc(100vw - 20px));
    padding: 8px 10px 8px 18px;
    border: 1px solid var(--ambar);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra);
  }
  .pausada {
    border-color: var(--linha-forte);
  }
  .gota {
    flex: none;
    width: 24px;
    height: 24px;
    margin-right: 8px;
    border-radius: 50% 50% 50% 8%;
    rotate: 135deg;
    background: var(--ambar);
    scale: calc(0.8 + var(--n) * 0.45);
    box-shadow: 0 0 0 calc(var(--n) * 12px) rgb(249 181 43 / 0.22);
    transition: scale 120ms, box-shadow 120ms;
  }
  .pausada .gota {
    background: var(--linha-forte);
  }
  .fala {
    min-width: 0;
    min-height: var(--alvo);
    text-align: left;
    font-size: 13.5px;
  }
  b {
    font-weight: 600;
  }
  .tempo {
    font-variant-numeric: tabular-nums;
    font-weight: 500;
    color: var(--tinta-2);
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .so {
    width: var(--alvo);
    padding: 0;
    justify-content: center;
  }
  .barras {
    width: 11px;
    height: 14px;
    border-inline: 4px solid var(--tinta);
  }
  .ruim {
    color: var(--critico);
  }
  @media (max-width: 760px) {
    :global(body:has(.ouvindo)) {
      padding-top: 76px;
    }
    .ouvindo {
      left: 50%;
    }
    .gota {
      margin-right: 2px;
    }
    .ouvindo {
      padding-left: 12px;
      gap: 5px;
    }
  }
</style>
