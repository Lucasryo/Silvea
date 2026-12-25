<script lang="ts">
  import type { Snippet } from 'svelte';
  /** Duas fotos no mesmo lugar e uma divisa que anda com o dedo, com o mouse ou com as setas. */
  interface Props { antes: string; depois: string; razao: number; dizAntes: string; dizDepois: string; cantos: Snippet }
  const { antes, depois, razao, dizAntes, dizDepois, cantos }: Props = $props();
  let x = $state(50);
  let caixa: HTMLDivElement;
  let pega = $state(false);
  function vai(e: PointerEvent): void {
    const r = caixa.getBoundingClientRect();
    x = Math.max(0, Math.min(100, ((e.clientX - r.left) / r.width) * 100));
  }
  function tecla(e: KeyboardEvent): void {
    const d = { ArrowLeft: -2, ArrowRight: 2, PageDown: -10, PageUp: 10, Home: -100, End: 100 }[e.key];
    if (!d) return;
    e.preventDefault();
    x = Math.max(0, Math.min(100, x + d));
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="divisa" bind:this={caixa} style:aspect-ratio={razao} style:--razao={razao} onpointerdown={(e) => { if ((e.target as HTMLElement).closest('select')) return; pega = true; caixa.setPointerCapture(e.pointerId); vai(e); }} onpointermove={(e) => pega && vai(e)} onpointerup={() => (pega = false)} onpointercancel={() => (pega = false)}>
  <img src={depois} alt={dizDepois} draggable="false" />
  <img src={antes} alt={dizAntes} draggable="false" style:clip-path="inset(0 {100 - x}% 0 0)" />
  <span class="fio" style:left="{x}%"><button type="button" role="slider" aria-label="Divisa entre as duas fotos" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(x)} aria-valuetext="{Math.round(x)}% da foto de antes" class={{ pega }} onkeydown={tecla}><svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path d="M9 7l-5 5 5 5M15 7l5 5-5 5" /></svg></button></span>
  {@render cantos()}
</div>

<style>
  .divisa {
    position: relative;
    width: min(100%, calc(min(68dvh, 680px) * var(--razao)));
    margin-inline: auto;
    border-radius: var(--r-g);
    background: var(--bandeja);
    overflow: hidden;
    cursor: ew-resize;
    touch-action: pan-y;
    user-select: none;
  }
  img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    pointer-events: none;
  }
  .fio {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    margin-left: -1px;
    background: var(--cor);
  }
  button {
    position: absolute;
    top: 50%;
    left: 50%;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 50%;
    background: var(--cor);
    box-shadow: var(--sombra);
    cursor: ew-resize;
    transform: translate(-50%, -50%);
    transition: scale 180ms var(--curva);
    color: var(--sobre-cor);
  }
  button.pega {
    scale: 0.9;
  }
  path {
    fill: none;
    stroke: var(--sobre-cor);
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
