<script lang="ts">
  import type { Folga } from './console';
  import { porCento } from './console';
  /**
   * A gota da folga. A meta de 30 dias deixa alguns minutos para falhar, e cada falha bebe um pouco.
   * O nível é o que ainda resta: gota cheia pode subir versão sem medo, gota no fim pede calma.
   */
  const { f }: { f: Folga } = $props();
  const resta = $derived(Math.max(0, f.cabe_min - f.gasto_min));
  const parte = $derived(f.cabe_min ? resta / f.cabe_min : 1);
  const min = (n: number): string => (n < 10 ? n.toLocaleString('pt-BR', { maximumFractionDigits: 1 }) : Math.floor(n).toLocaleString('pt-BR'));
  const id = $props.id();
</script>

<figure>
  <svg viewBox="0 0 100 124" role="img" aria-label="Restam {min(resta)} de {min(f.cabe_min)} minutos de folga nos 30 dias">
    <defs><clipPath id="{id}-c"><path d="M50 4C50 4 94 48 94 78A44 44 0 0 1 6 78C6 48 50 4 50 4Z" /></clipPath></defs>
    <path class="casca" d="M50 4C50 4 94 48 94 78A44 44 0 0 1 6 78C6 48 50 4 50 4Z" />
    <g clip-path="url(#{id}-c)"><g class="nivel" style:transform="translateY({4 + (1 - parte) * 118}px)"><path class={{ onda: true, pouco: parte < 0.2 }} d="M-100 6Q-75 0-50 6T0 6T50 6T100 6T150 6T200 6V140H-100Z" /></g></g>
  </svg>
  <figcaption><b>{min(resta)} min</b><span>de folga, dos {min(f.cabe_min)} que a meta de {porCento(f.alvo, 1)} deixa em 30 dias.</span><span class="apoio">{porCento(f.bom)} dos pedidos atendidos bem.</span></figcaption>
</figure>

<style>
  figure {
    display: flex;
    align-items: center;
    gap: 18px;
    margin: 0;
  }
  svg {
    width: 84px;
    height: 104px;
    overflow: visible;
  }
  .casca {
    fill: var(--nevoa);
    stroke: var(--linha-forte);
    stroke-width: 1.5;
  }
  .nivel {
    transition: transform 900ms var(--curva);
  }
  .onda {
    fill: var(--cor);
    animation: onda 5s linear infinite;
  }
  .pouco {
    fill: var(--critico);
  }
  @keyframes onda {
    to {
      transform: translateX(-100px);
    }
  }
  figcaption {
    display: grid;
    gap: 2px;
    max-width: 230px;
  }
  b {
    font-size: 24px;
    font-weight: 600;
    letter-spacing: -0.025em;
    line-height: 1.15;
  }
  @media (prefers-reduced-motion: reduce) {
    .onda {
      animation: none;
    }
  }
</style>
