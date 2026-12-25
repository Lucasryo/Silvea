<script lang="ts">
  /** A gota da Silvea, viva: respira parada, abre ondas quando ouve, solta uma gotinha que roda em volta quando lê,
   * pousa quando responde e respinga quando fez. É só desenho. */
  const { t = 84, jeito = 'calma' }: { t?: number; jeito?: 'calma' | 'ouve' | 'le' | 'pousa' | 'feito' } = $props();
  const id = $props.id();
</script>

<span class={['gota-viva', jeito]} style:--t="{t}px" aria-hidden="true">
  <i class="onda"></i><i class="onda dois"></i>{#if jeito === 'le'}<i class="volta-e-meia"></i>{:else if jeito === 'feito'}<i class="respingo"></i>{/if}
  <svg viewBox="0 0 100 100">
    <defs>
      <radialGradient id="{id}m" cx="36%" cy="30%" r="78%"><stop offset="0" stop-color="#ffe2a3" /><stop offset="0.38" stop-color="#fbbf47" /><stop offset="0.74" stop-color="#f3a51a" /><stop offset="1" stop-color="#d98306" /></radialGradient>
      <radialGradient id="{id}b" cx="70%" cy="82%" r="34%"><stop offset="0" stop-color="#ffdf94" stop-opacity="0.95" /><stop offset="1" stop-color="#ffdf94" stop-opacity="0" /></radialGradient>
      <linearGradient id="{id}v" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#fff" /><stop offset="1" stop-color="#fff3d6" /></linearGradient>
      <clipPath id="{id}c"><path d="M50 4C50 4 88 40 88 63A38 36 0 0 1 12 63C12 40 50 4 50 4Z" /></clipPath>
    </defs>
    <g class="corpo" clip-path="url(#{id}c)">
      <rect width="100" height="100" fill="url(#{id}m)" /><rect width="100" height="100" fill="url(#{id}b)" />
      <path class="veio" d="M50 -4C50 24 26 32 30 54S68 70 68 90C68 100 62 108 54 112" fill="none" stroke="url(#{id}v)" stroke-width="9" stroke-linecap="round" />
      <ellipse class="luz" cx="33" cy="47" rx="6.5" ry="12" fill="#fff" opacity="0.6" transform="rotate(26 33 47)" />
    </g>
  </svg>
</span>

<style>
  .gota-viva {
    position: relative;
    display: inline-grid;
    flex: none;
    place-items: center;
    width: var(--t);
    height: var(--t);
  }
  svg {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: visible;
    filter: drop-shadow(0 calc(var(--t) * 0.05) calc(var(--t) * 0.1) rgb(190 116 6 / 0.34));
  }
  .corpo {
    transform-origin: 50% 88%;
    animation: respira 4.2s ease-in-out infinite alternate;
  }
  .veio {
    transform-origin: 50% 60%;
    animation: corre 6.4s ease-in-out infinite alternate;
  }
  .luz {
    animation: brilha 4.2s ease-in-out infinite alternate;
  }
  .onda {
    position: absolute;
    inset: 4%;
    border-radius: 50%;
    background: var(--cor);
    opacity: 0;
  }
  .ouve .onda {
    animation: abre 1.7s ease-out infinite;
  }
  .ouve .dois {
    animation-delay: 0.85s;
  }
  .ouve .corpo {
    animation-duration: 0.7s;
  }
  .le .corpo {
    animation: cai 0.62s var(--curva) infinite alternate;
  }
  /* A gotinha que se solta e roda: pensar é isto, e não três pontos. */
  .volta-e-meia {
    position: absolute;
    inset: -14%;
    animation: ronda 1.15s cubic-bezier(0.5, 0.15, 0.5, 0.85) infinite;
  }
  .volta-e-meia::before {
    position: absolute;
    top: 0;
    left: 50%;
    width: calc(var(--t) * 0.17);
    height: calc(var(--t) * 0.17);
    margin-left: calc(var(--t) * -0.085);
    border-radius: 50%;
    background: var(--cor);
    content: '';
  }
  .pousa svg,
  .feito svg {
    animation: pousa 520ms var(--curva);
  }
  .feito .onda:first-child {
    animation: abre 700ms ease-out;
  }
  .respingo {
    --d: calc(var(--t) * 0.52);
    --m: calc(var(--t) * 0.37);
    position: absolute;
    width: calc(var(--t) * 0.13);
    height: calc(var(--t) * 0.13);
    border-radius: 50%;
    box-shadow: 0 calc(-1 * var(--d)) var(--cor), var(--m) calc(-1 * var(--m)) var(--cor), var(--d) 0 var(--cor), var(--m) var(--m) var(--cor), calc(-1 * var(--m)) var(--m) var(--cor), calc(-1 * var(--d)) 0 var(--cor), calc(-1 * var(--m)) calc(-1 * var(--m)) var(--cor);
    opacity: 0;
    animation: respinga 640ms var(--curva) 60ms;
  }
  .le .veio {
    animation: corre 0.8s ease-in-out infinite alternate;
  }
  @keyframes respira {
    from {
      transform: scale(1.02, 0.97) skewX(-1.2deg);
    }
    to {
      transform: scale(0.97, 1.02) skewX(1.4deg);
    }
  }
  @keyframes corre {
    from {
      transform: translateX(-5px) rotate(-7deg);
    }
    to {
      transform: translateX(5px) rotate(8deg);
    }
  }
  @keyframes brilha {
    to {
      opacity: 0.85;
      translate: 1.5px 1px;
    }
  }
  @keyframes cai {
    from {
      transform: translateY(-4px) scale(0.95, 1.04);
    }
    to {
      transform: translateY(2px) scale(1.04, 0.95);
    }
  }
  @keyframes ronda {
    to {
      transform: rotate(1turn);
    }
  }
  @keyframes pousa {
    0% {
      transform: translateY(-22%) scale(0.92, 1.1);
    }
    38% {
      transform: scale(1.12, 0.86);
    }
    68% {
      transform: scale(0.96, 1.05);
    }
  }
  @keyframes respinga {
    0% {
      opacity: 1;
      transform: scale(0.4);
    }
    60% {
      opacity: 1;
    }
    100% {
      opacity: 0;
      transform: scale(1.65);
    }
  }
  @keyframes abre {
    from {
      opacity: 0.34;
      transform: scale(0.7);
    }
    to {
      opacity: 0;
      transform: scale(1.75);
    }
  }
</style>
