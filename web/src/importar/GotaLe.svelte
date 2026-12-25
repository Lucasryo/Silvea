<script lang="ts">
  /** A gota que lê: os arquivos caem nela, e ela enche do pé até a ponta conforme o trabalho anda. */
  const { nivel, viva = false, caem = [], t = 168 }: { nivel: number; viva?: boolean; caem?: { k: number; nome: string }[]; t?: number } = $props();
  const id = $props.id();
  const LADOS = [-46, 38, -14, 58, -64, 16];
</script>

<div class={['gota', { viva }]} style:width="{t}px" style:height="{t * 1.12}px" aria-hidden="true">
  {#each caem as c, i (c.k)}<span class="papel" style:--x="{LADOS[c.k % 6]}%" style:--i={i % 8}><i></i><i></i><b class="corta">{c.nome}</b></span>{/each}
  <svg viewBox="0 0 48 54">
    <defs><clipPath id="{id}g"><path d="M24 3C24 3 42 20 42 33.5A18 18 0 0 1 6 33.5C6 20 24 3 24 3Z" /></clipPath></defs>
    <path d="M24 3C24 3 42 20 42 33.5A18 18 0 0 1 6 33.5C6 20 24 3 24 3Z" class="vidro" />
    <g clip-path="url(#{id}g)"><g class="agua" style:transform="translateY({(1 - nivel) * 50}px)"><path class="onda" d="M-48 4.5q6-2.6 12 0t12 0 12 0 12 0 12 0 12 0 12 0 12 0V60H-48Z" /></g></g>
    <path d="M24 3C24 3 42 20 42 33.5A18 18 0 0 1 6 33.5C6 20 24 3 24 3Z" class="borda" />
  </svg>
</div>

<style>
  .gota {
    position: relative;
    flex: none;
  }
  svg {
    width: 100%;
    height: 100%;
    overflow: visible;
  }
  .vidro {
    fill: var(--suave);
  }
  .borda {
    fill: none;
    stroke: var(--cor);
    stroke-width: 1.1;
  }
  .agua {
    transition: transform 900ms var(--curva);
  }
  .onda {
    fill: var(--cor);
  }
  .viva .onda {
    animation: anda 2.6s linear infinite;
  }
  .viva svg {
    animation: respira 1.8s ease-in-out infinite alternate;
  }
  .papel {
    position: absolute;
    top: -34%;
    left: 50%;
    z-index: 1;
    display: grid;
    gap: 3px;
    width: 74px;
    margin-left: -37px;
    padding: 8px 7px 6px;
    border: 1px solid var(--linha-forte);
    border-radius: 5px;
    background: var(--papel);
    box-shadow: var(--sombra);
    font-size: 9px;
    opacity: 0;
    animation: cai 1.1s var(--curva) calc(var(--i) * 110ms) both;
  }
  .papel i {
    height: 3px;
    border-radius: 2px;
    background: var(--linha);
  }
  .papel i + i {
    width: 62%;
  }
  .papel b {
    margin-top: 3px;
    font-weight: 550;
  }
  @keyframes cai {
    0% {
      opacity: 0;
      transform: translate(var(--x), -90px) rotate(-9deg);
    }
    30% {
      opacity: 1;
      transform: translate(var(--x), 0) rotate(4deg);
    }
    55% {
      opacity: 1;
      transform: translate(calc(var(--x) * 0.4), 40px) rotate(0) scale(0.8);
    }
    100% {
      opacity: 0;
      transform: translate(0, 118px) scale(0.12);
    }
  }
  @keyframes anda {
    to {
      transform: translateX(24px);
    }
  }
  @keyframes respira {
    to {
      transform: scale(1.025);
    }
  }
</style>
