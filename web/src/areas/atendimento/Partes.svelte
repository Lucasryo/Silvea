<script lang="ts">
  import type { Parte, ParteId } from '../sistemas';
  import type { Vivo } from './vivo.svelte';

  /** A consulta da profissão, inteira numa régua: cada parte com o que tem agora. Tocar troca o meio da folha, e o texto continua. */
  const { partes, parte, vivo, texto, onmuda }: { partes: Parte[]; parte: ParteId; vivo: Vivo; texto: string; onmuda: (p: ParteId) => void } = $props();
  let nav: HTMLElement;
  $effect(() => {
    void parte;
    const b = nav.querySelector<HTMLElement>('[aria-current]');
    if (b && (b.offsetLeft < nav.scrollLeft || b.offsetLeft + b.offsetWidth > nav.scrollLeft + nav.clientWidth)) nav.scrollTo({ left: b.offsetLeft - 16 });
  });
</script>

<nav class="partes sobe" aria-label="Partes do atendimento" bind:this={nav} style:--n={partes.length}>
  {#each partes as p (p.id)}
    <button aria-current={p.id === parte ? 'true' : undefined} onclick={() => onmuda(p.id)}><b class="corta">{p.nome}</b><small class={['corta', { tarde: vivo.tarde(p) }]}>{(p.id === 'texto' ? texto : vivo.diz(p)) || ' '}</small></button>
  {/each}
</nav>

<style>
  .partes {
    position: relative;
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(140px, 1fr));
    overflow-x: auto;
    scrollbar-width: none;
    border-bottom: 1px solid var(--linha);
  }
  button {
    position: relative;
    min-width: 0;
    min-height: 56px;
    padding: 6px 10px 9px;
    border-radius: var(--r) var(--r) 0 0;
    line-height: 1.35;
    text-align: left;
    transition: background-color 140ms;
  }
  button:hover {
    background: var(--nevoa);
  }
  button::after {
    content: '';
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    height: 3px;
    border-radius: 3px 3px 0 0;
    background: var(--cor);
    transform: scaleX(0);
    transition: transform 280ms var(--curva);
  }
  [aria-current]::after {
    transform: none;
  }
  b,
  small {
    display: block;
  }
  b {
    color: var(--tinta-2);
    font-weight: 600;
  }
  [aria-current] b {
    color: var(--tinta);
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .tarde {
    color: var(--atencao);
    font-weight: 600;
  }
</style>
