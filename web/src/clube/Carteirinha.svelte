<script lang="ts">
  import { mesCurto } from './datas';
  import type { Dia } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';

  /** O cartão que a pessoa leva. A água é o que ela já usou neste período, e ele se inclina para quem passa a mão. */
  interface Props { plano: string; nome: string; desde: Dia; nivel: number; parado?: boolean; clinica: string }
  const { plano, nome, desde, nivel, parado = false, clinica }: Props = $props();
  let g = $state({ x: 0, y: 0 });
  function mexe(e: PointerEvent & { currentTarget: HTMLElement }): void {
    if (e.pointerType !== 'mouse') return;
    const r = e.currentTarget.getBoundingClientRect();
    g = { x: ((e.clientX - r.x) / r.width - 0.5) * 2, y: ((e.clientY - r.y) / r.height - 0.5) * 2 };
  }
</script>

<div class="mesa" role="presentation" onpointermove={mexe} onpointerleave={() => (g = { x: 0, y: 0 })}>
  <div class={['cartao sempre-claro', { parado }]} style:transform="rotateY({g.x * 9}deg) rotateX({g.y * -9}deg)" style:--brilho="{50 + g.x * 40}%">
    <svg class="agua" viewBox="0 0 400 252" preserveAspectRatio="none" aria-hidden="true"><path style:transform="translateY({252 - nivel * 214}px)" d="M0 10C70-6 130 24 200 10S330-6 400 10V260H0Z" /></svg>
    <span class="topo"><Gota t={20} /><b>silvea</b><em>{clinica}</em></span>
    <strong>{plano}</strong>
    <span class="pe"><b>{nome}</b><small>desde {mesCurto(desde)}</small></span>
  </div>
</div>

<style>
  .mesa {
    perspective: 900px;
  }
  .cartao {
    position: relative;
    display: flex;
    flex-direction: column;
    aspect-ratio: 1.6;
    max-width: 340px;
    margin: 0 auto;
    padding: 18px 20px;
    border-radius: 16px;
    background: #17181a;
    box-shadow: 0 1px 2px rgb(20 20 22 / 0.3), 0 18px 34px -18px rgb(20 20 22 / 0.55);
    color: #fff;
    overflow: hidden;
    transition: transform 260ms var(--curva), filter 260ms;
  }
  .cartao::after {
    content: '';
    position: absolute;
    inset: 0;
    background: radial-gradient(circle at var(--brilho) 0%, rgb(255 255 255 / 0.2), transparent 55%);
  }
  .parado {
    filter: grayscale(0.85) brightness(1.15);
  }
  .agua {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .agua path {
    fill: color-mix(in srgb, var(--cor) 92%, #17181a);
    transition: transform 900ms var(--curva);
  }
  .topo,
  .pe,
  strong {
    position: relative;
    z-index: 1;
  }
  .topo {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 15px;
    letter-spacing: -0.03em;
  }
  em {
    margin-left: auto;
    font-size: 12.5px;
    font-style: normal;
    letter-spacing: 0;
  }
  strong {
    margin: auto 0;
    font-size: 25px;
    font-weight: 650;
    letter-spacing: -0.035em;
    line-height: 1.1;
  }
  .pe {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
  .pe b {
    font-weight: 600;
  }
  .pe small {
    font-size: 12.5px;
    white-space: nowrap;
  }
</style>
