<script lang="ts">
  import type { Snippet } from 'svelte';
  import { aoLado, origemDe } from './lugar';

  /** Cartão que aparece ao parar o mouse ou o foco. Só mostra: nada que importa mora só aqui. */
  interface Props {
    children: Snippet;
    cartao: Snippet;
    /** Chamado quando vai abrir, para buscar o que falta. */
    onabre?: () => void;
    largura?: number;
  }
  const { children, cartao, onabre, largura = 300 }: Props = $props();
  let aberto = $state(false);
  let caixa = $state<HTMLDivElement>();
  let pos = $state({ x: 0, y: 0 });
  let t: ReturnType<typeof setTimeout> | undefined;
  let dono: HTMLSpanElement;

  function entra(ms: number): void {
    clearTimeout(t);
    if (aberto || matchMedia('(hover: none)').matches) return;
    t = setTimeout(() => {
      aberto = true;
      onabre?.();
    }, ms);
  }
  function sai(): void {
    clearTimeout(t);
    t = setTimeout(() => (aberto = false), 120);
  }
  $effect(() => {
    if (!aberto || !caixa) return;
    const c = caixa;
    c.showPopover();
    const poe = (): void => void (pos = aoLado(origemDe(dono.firstElementChild ?? dono), { w: c.offsetWidth, h: c.offsetHeight }, { w: innerWidth, h: innerHeight }));
    poe();
    const o = new ResizeObserver(poe);
    o.observe(c);
    return () => {
      o.disconnect();
      clearTimeout(t);
    };
  });
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (aberto = false)} />
<!-- svelte-ignore a11y_no_static_element_interactions -->
<span
  bind:this={dono}
  class="dono"
  onpointerenter={() => entra(380)}
  onpointerleave={sai}
  onpointerdown={() => {
    clearTimeout(t);
    aberto = false;
  }}
  onfocusin={(e) => (e.target as Element).matches(':focus-visible') && entra(500)}
  onfocusout={sai}
>
  {@render children()}
  {#if aberto}
    <div bind:this={caixa} popover="manual" class="espia" style:width="{largura}px" style:left="{pos.x}px" style:top="{pos.y}px">{@render cartao()}</div>
  {/if}
</span>

<style>
  .dono {
    display: contents;
  }
  .espia {
    position: fixed;
    margin: 0;
    padding: 16px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    color: var(--tinta);
    box-shadow: var(--sombra);
    font-size: 13px;
    pointer-events: none;
    animation: nasce 200ms var(--curva);
  }
  @keyframes nasce {
    from {
      opacity: 0;
      transform: translateY(6px) scale(0.97);
    }
  }
</style>
