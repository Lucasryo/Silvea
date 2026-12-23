<script lang="ts">
  import type { Peca } from './empresa';

  /**
   * O caminho de um pedido, da pessoa até a cópia. As peças são botões de verdade; as linhas são medidas a partir delas,
   * então o desenho aguenta uma peça a mais e a tela em pé. A gota anda só onde os dois lados estão no ar.
   */
  const { pecas, semQueda, onabre }: { pecas: Peca[]; semQueda: (p: Peca) => boolean; onabre: (id: string, e: Event) => void } = $props();
  const COLUNA = (id: string): number => (id.startsWith('servidor') ? 1 : id === 'entrada' ? 0 : id === 'reserva' || id === 'copia' ? 3 : 2);
  const vigia = $derived(pecas.find((p) => p.id === 'vigia'));
  const colunas = $derived([0, 1, 2, 3].map((n) => pecas.filter((p) => p !== vigia && COLUNA(p.id) === n)).filter((l) => l.length));
  const servidores = $derived(pecas.filter((p) => p.id.startsWith('servidor')).map((p) => p.id));
  const porta = $derived(pecas.some((p) => p.id === 'entrada'));
  const fios = $derived<[string, string][]>([...(porta ? [['gente', 'entrada'] as [string, string]] : []), ...servidores.map((p): [string, string] => [porta ? 'entrada' : 'gente', p]), ...servidores.flatMap((p) => ['banco', 'ia', 'ouvido'].map((x): [string, string] => [p, x])), ['banco', 'reserva'], ['banco', 'copia']]);
  let caixa: HTMLElement;
  let traco = $state.raw<{ id: string; d: string; vai: boolean }[]>([]);
  let area = $state.raw([0, 0]);
  const NO_AR = $derived(new Set(['gente', ...pecas.filter((p) => p.no_ar).map((p) => p.id)]));
  function mede(): void {
    const b = caixa.getBoundingClientRect();
    area = [b.width, b.height];
    const em_pe = matchMedia('(max-width: 860px)').matches;
    const q = (id: string): DOMRect | undefined => caixa.querySelector(`[data-peca="${id}"]`)?.getBoundingClientRect();
    traco = fios.flatMap(([a, z]) => {
      const [m, n] = [q(a), q(z)];
      if (!m || !n) return [];
      const [x1, y1, x2, y2] = em_pe ? [m.left + m.width / 2, m.bottom, n.left + n.width / 2, n.top] : [m.right, m.top + m.height / 2, n.left, n.top + n.height / 2];
      const [ax, ay, bx, by] = [x1 - b.left, y1 - b.top, x2 - b.left, y2 - b.top].map(Math.round) as [number, number, number, number];
      const d = em_pe ? `M${ax} ${ay}C${ax} ${(ay + by) / 2} ${bx} ${(ay + by) / 2} ${bx} ${by}` : `M${ax} ${ay}C${(ax + bx) / 2} ${ay} ${(ax + bx) / 2} ${by} ${bx} ${by}`;
      return [{ id: `${a}-${z}`, d, vai: NO_AR.has(a) && NO_AR.has(z) }];
    });
  }
  $effect(() => {
    void [pecas, fios];
    const o = new ResizeObserver(mede);
    o.observe(caixa);
    return () => o.disconnect();
  });
</script>

<div class="desenho" bind:this={caixa}>
  <svg width={area[0]} height={area[1]} aria-hidden="true">{#each traco as t (t.id)}<path d={t.d} class={{ parado: !t.vai }} />{/each}</svg>
  {#each traco.filter((t) => t.vai) as t, i (t.id)}<i class="gota" aria-hidden="true" style:offset-path="path('{t.d}')" style:animation-delay="{(i * 0.63) % 3.1}s"></i>{/each}
  <div class="coluna"><span class="gente" data-peca="gente">Quem usa</span></div>
  {#each colunas as l, i (i)}<div class="coluna">{#each l as p (p.id)}<button data-peca={p.id} class={{ fora: !p.no_ar, caiu: !p.no_ar && !semQueda(p) }} onclick={(e) => onabre(p.id, e)}><b>{p.nome}</b><small>{!p.no_ar && !semQueda(p) ? 'Fora do ar. ' : !p.no_ar ? 'Falta ligar. ' : ''}{p.texto}</small></button>{/each}</div>{/each}
</div>
{#if vigia}<button class={['vigia', { caiu: !vigia.no_ar }]} onclick={(e) => onabre('vigia', e)}><b>{vigia.nome}</b> <span>{vigia.texto}</span></button>{/if}

<style>
  .desenho {
    position: relative;
    display: grid;
    grid-template-columns: 74px;
    grid-auto-columns: minmax(0, 1fr);
    grid-auto-flow: column;
    gap: clamp(28px, 4vw, 60px);
    padding: 30px clamp(16px, 2.4vw, 32px);
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  svg {
    position: absolute;
    inset: 0;
  }
  path {
    fill: none;
    stroke: var(--linha-forte);
    stroke-width: 1.5;
  }
  .parado {
    stroke-dasharray: 3 5;
  }
  .coluna {
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 16px;
  }
  .gente {
    padding: 8px 0;
    color: var(--tinta-2);
    text-align: center;
  }
  button {
    min-height: 76px;
    padding: 12px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: #fff;
    box-shadow: inset 3px 0 var(--cor);
    transition:
      border-color 140ms,
      transform 180ms var(--curva);
  }
  button:hover {
    border-color: var(--tinta-3);
    transform: translateY(-1px);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    margin-top: 2px;
    color: var(--tinta-2);
    font-size: 13px;
    line-height: 1.35;
  }
  .vigia {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 10px;
    width: 100%;
    min-height: 44px;
    margin-top: -14px;
    align-items: center;
    box-shadow: none;
    border-color: var(--linha);
  }
  .fora {
    border-style: dashed;
    background: var(--nevoa);
    box-shadow: none;
  }
  .caiu {
    border: 1px solid var(--critico);
    background: #fff;
    box-shadow: inset 3px 0 var(--critico);
  }
  .caiu small {
    color: var(--critico);
  }
  .gota {
    position: absolute;
    top: 0;
    left: 0;
    width: 8px;
    height: 8px;
    border-radius: 50% 50% 50% 0;
    background: var(--cor);
    offset-rotate: auto 45deg;
    animation: anda 3.1s cubic-bezier(0.45, 0, 0.4, 1) infinite backwards;
    pointer-events: none;
  }
  @keyframes anda {
    0% {
      offset-distance: 0%;
      opacity: 0;
    }
    12%,
    60% {
      opacity: 1;
    }
    72%,
    100% {
      offset-distance: 100%;
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .gota {
      display: none;
    }
  }
  @media (max-width: 860px) {
    .desenho {
      grid-template-columns: minmax(0, 1fr);
      grid-auto-flow: row;
      gap: 34px;
      padding: 18px 14px;
    }
    .coluna {
      flex-flow: row wrap;
      align-items: stretch;
      gap: 10px;
    }
    .coluna button {
      flex: 1 1 28%;
      min-width: 126px;
      padding: 10px 11px;
    }
    .gente {
      padding: 0;
    }
  }
</style>
