<script lang="ts">
  import { prefersReducedMotion } from 'svelte/motion';
  import { curva } from '../caixa/rio';
  import { reais } from '../nucleo/dinheiro';
  import { alta, diaLongo, MESES, somaDias } from '../nucleo/tempo';
  import type { Centavos, Dia, Id } from '../nucleo/tipos';
  import { casa, emDia, type Falta } from './regra';

  /**
   * Noventa dias de caixa como um nível de água, e as contas penduradas embaixo, cada uma no seu dia. Puxar uma conta
   * para o lado mostra na hora se a água volta a cobrir. Nada é gravado aqui: quem grava é o botão da tela.
   */
  export interface Presa { i: number; id: Id | null; nome: string; valor: Centavos; dia: Dia; era: Dia }
  interface Props { v: Centavos[]; antes: Centavos[] | null; hoje: Dia; falta: Falta | null; contas: Presa[]; onmove: (i: number, dia: Dia) => void; onsolta: (i: number) => void; ondia: (d: Dia) => void }
  const { v, antes, hoje, falta, contas, onmove, onsolta, ondia }: Props = $props();
  let w = $state(0);
  const id = $props.id();
  const ALTO = 24;
  const FUNDO = 204;
  const PE = 232;
  /** No dedo a raia abre para o alvo caber sem encostar no de baixo. */
  const dedo = matchMedia('(pointer: coarse)').matches;
  const RAIA = dedo ? 44 : 30;
  const ALVO = dedo ? 44 : 34;
  const n = $derived(v.length);
  const passo = $derived(w / Math.max(1, n));
  const x = (i: number): number => passo * (i + 0.5);
  const todos = $derived(antes ? [...v, ...antes] : v);
  const teto = $derived(Math.max(1, ...todos));
  const piso = $derived(Math.min(0, ...todos));
  const y = (q: Centavos): number => ALTO + ((teto - q) / (teto - piso)) * (FUNDO - ALTO);
  const pontos = (q: Centavos[]): { x: number; y: number }[] => q.map((s, i) => ({ x: x(i), y: y(s) }));
  const traco = $derived(w ? curva(pontos(v)) : '');
  const area = $derived(traco && `${traco}L${x(n - 1)} ${y(0)}L${x(0)} ${y(0)}Z`);
  const meses = $derived(v.map((_, i) => ({ i, d: somaDias(hoje, i) })).filter(({ d, i }) => d.endsWith('-01') || i === 0));
  /** Uma ou duas marcas redondas, para se saber a altura sem ler número em todo ponto. */
  const marcas = $derived.by(() => {
    const vao = teto - piso;
    const p = [1, 2, 5, 10].map((k) => k * 10 ** Math.floor(Math.log10(vao / 3))).find((k) => vao / k <= 4) ?? vao;
    return Array.from({ length: 12 }, (_, k) => (k - 5) * p).filter((k) => k !== 0 && k > piso && k < teto && Math.abs(y(k) - y(0)) > 18);
  });
  const curto = (q: Centavos): string => (Math.abs(q) >= 100_000 ? `${q < 0 ? '\u2212 ' : ''}R$ ${Math.round(Math.abs(q) / 100_000)} mil` : reais(q));

  /** As contas em raias: as maiores escolhem primeiro, com nome se couber, e a que não acha lugar fica só na lista. */
  const raio = (q: Centavos, maior: Centavos): number => 6 + 7 * Math.sqrt(q / Math.max(1, maior));
  const postas = $derived.by(() => {
    if (!w) return [];
    const raias = w < 560 ? 4 : 3;
    const maior = Math.max(1, ...contas.map((c) => c.valor));
    const ocupa: [number, number][][] = Array.from({ length: raias }, () => []);
    const cabe = (r: number, a: number, b: number): boolean => a >= -2 && b <= w + 2 && ocupa[r]!.every(([c, d]) => b < c || a > d);
    return [...contas].sort((a, b) => b.valor - a.valor || a.i - b.i).slice(0, w < 560 ? 8 : 16).flatMap((c) => {
      const cx = x(casa(c.dia, hoje));
      const r = raio(c.valor, maior);
      const nome = c.nome.length > 18 ? `${c.nome.slice(0, 17).trimEnd()}…` : c.nome;
      const largo = r + 8 + nome.length * 6.6;
      for (const com of [1, -1, 0]) {
        for (let k = 0; k < raias; k++) {
          const [a, b] = com === 1 ? [cx - r - 3, cx + largo] : com === -1 ? [cx - largo, cx + r + 3] : [cx - r - 3, cx + r + 3];
          if (!cabe(k, a!, b!)) continue;
          ocupa[k]!.push([a!, b!]);
          return [{ ...c, cx, r, k, com, curto: nome }];
        }
      }
      return [];
    }).sort((a, b) => (a.dia < b.dia ? -1 : a.dia > b.dia ? 1 : a.i - b.i));
  });
  const alto = $derived(PE + RAIA * (Math.max(-1, ...postas.map((c) => c.k)) + 1) + 6);

  let olha = $state<number | null>(null);
  const vez = $derived(olha ?? (falta ? casa(falta.dia, hoje) : 0));
  const diz = (i: number): string => `${alta(diaLongo(somaDias(hoje, i)))}: ${v[i]! < 0 ? `faltam ${reais(-v[i]!)}` : `sobram ${reais(v[i]!)}`}`;
  const onde = (e: PointerEvent): number => {
    const r = (e.currentTarget as Element).getBoundingClientRect();
    return Math.max(0, Math.min(n - 1, Math.floor((e.clientX - r.x) / passo)));
  };
  function anda(e: KeyboardEvent): void {
    const d = { ArrowRight: 1, ArrowLeft: -1, PageUp: 7, PageDown: -7, Home: -n, End: n }[e.key];
    if (e.key === 'Enter') return ondia(somaDias(hoje, vez));
    if (!d) return;
    e.preventDefault();
    olha = Math.max(0, Math.min(n - 1, vez + d));
  }

  // --- Puxar uma conta: o dedo leva, a água responde. As setas fazem o mesmo.
  let puxa = $state.raw<{ i: number; x0: number; de: number; andou: boolean } | null>(null);
  function pega(e: PointerEvent, c: Presa): void {
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    puxa = { i: c.i, x0: e.clientX, de: casa(c.dia, hoje), andou: false };
  }
  function leva(e: PointerEvent): void {
    if (!puxa || (!puxa.andou && Math.abs(e.clientX - puxa.x0) < 4)) return;
    if (!puxa.andou) puxa = { ...puxa, andou: true };
    const p = Math.max(0, Math.min(n - 1, puxa.de + Math.round((e.clientX - puxa.x0) / passo)));
    onmove(puxa.i, somaDias(hoje, p));
  }
  function larga(c: Presa): void {
    if (puxa && !puxa.andou) ondia(c.dia);
    puxa = null;
  }
  function tecla(e: KeyboardEvent, c: Presa): void {
    const d = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 7, PageDown: -7 }[e.key];
    if (e.key === 'Home' || e.key === 'Escape' || e.key === 'Backspace') { if (c.dia !== c.era) { e.preventDefault(); e.stopPropagation(); onsolta(c.i); } return; }
    if (!d) return;
    e.preventDefault();
    onmove(c.i, somaDias(hoje, Math.max(0, Math.min(n - 1, casa(c.dia, hoje) + d))));
  }
</script>

<div class="agua" bind:clientWidth={w} style:height="{alto}px">
  <div class="toque" role="slider" tabindex="0" aria-label="Dia, nos próximos 90" aria-valuemin={1} aria-valuemax={n} aria-valuenow={vez + 1} aria-valuetext={diz(vez)}
    onkeydown={anda} onblur={() => (olha = null)} onpointermove={(e) => (olha = onde(e))} onpointerdown={(e) => (olha = onde(e))} onpointerleave={() => (olha = null)} onclick={() => ondia(somaDias(hoje, vez))}></div>
  {#if w}
    <svg width={w} height={alto} aria-hidden="true">
      <defs>
        <pattern id="{id}l" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="7" height="7" fill="var(--suave)" /><rect width="2.5" height="7" fill="color-mix(in srgb, var(--cor) 26%, var(--papel))" /></pattern>
        <pattern id="{id}f" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(-45)"><rect width="7" height="7" fill="var(--critico-suave)" /><rect width="2.5" height="7" fill="color-mix(in srgb, var(--critico) 26%, var(--papel))" /></pattern>
        <clipPath id="{id}c"><rect x="0" y="0" width={w} height={y(0)} /></clipPath>
        <clipPath id="{id}b"><rect x="0" y={y(0)} width={w} height={Math.max(0, FUNDO - y(0) + 8)} /></clipPath>
      </defs>
      {#each meses as m (m.i)}
        {#if m.i}<line x1={passo * m.i} x2={passo * m.i} y1={ALTO - 6} y2={PE - 14} stroke="var(--linha)" />{/if}
        {#if m.i || (meses[1]?.i ?? 99) * passo > 74}<text x={passo * m.i + 6} y={PE - 8}>{alta(MESES[Number(m.d.slice(5, 7)) - 1]!)}</text>{/if}
      {/each}
      {#each marcas as q (q)}<line x1="0" x2={w} y1={y(q)} y2={y(q)} stroke="var(--linha)" />{/each}
      <g class={{ sobe: !prefersReducedMotion.current }} style:transform-origin="0 {y(0)}px">
        <path d={area} fill="url(#{id}l)" clip-path="url(#{id}c)" />
        <path d={area} fill="url(#{id}f)" clip-path="url(#{id}b)" />
        {#if antes}<path d={curva(pontos(antes))} fill="none" stroke="var(--tinta-3)" stroke-width="1.5" stroke-dasharray="3 5" stroke-linecap="round" />{/if}
        <path d={traco} fill="none" stroke="var(--cor)" stroke-width="2.5" stroke-linecap="round" clip-path="url(#{id}c)" />
        <path d={traco} fill="none" stroke="var(--critico)" stroke-width="2.5" stroke-linecap="round" clip-path="url(#{id}b)" />
      </g>
      <line x1="0" x2={w} y1={y(0)} y2={y(0)} stroke="var(--tinta-2)" />
      {#each marcas as q (q)}<text class="marca" x={w - 4} y={y(q) - 4} text-anchor="end">{curto(q)}</text>{/each}
      <text class="marca" x={w - 4} y={y(0) - 4} text-anchor="end">R$ 0</text>
      <line x1={x(vez)} x2={x(vez)} y1={ALTO - 4} y2={PE - 18} stroke="var(--tinta)" stroke-dasharray="3 4" />
      <circle cx={x(vez)} cy={y(v[vez]!)} r="5.5" fill={v[vez]! < 0 ? 'var(--critico)' : 'var(--cor)'} stroke="var(--papel)" stroke-width="2.5" />
      {#each postas as c (c.i)}
        {const cy = $derived(PE + RAIA * c.k + RAIA / 2)}
        {#if c.dia !== c.era}{const ox = $derived(x(casa(c.era, hoje)))}<line x1={ox} x2={c.cx} y1={cy} y2={cy} stroke="var(--cor)" stroke-width="2" stroke-dasharray="2 5" stroke-linecap="round" /><circle cx={ox} cy={cy} r="4" fill="var(--papel)" stroke="var(--linha-forte)" stroke-width="2" />{/if}
      {/each}
    </svg>
    <span class="diz" style:left="{Math.max(96, Math.min(w - 96, x(vez)))}px" aria-hidden="true"><b>{v[vez]! < 0 ? `\u2212 ${reais(-v[vez]!)}` : reais(v[vez]!)}</b> {emDia(somaDias(hoje, vez), hoje)}</span>
    {#each postas as c (c.i)}
      <button
        type="button" class={['conta', { mexida: c.dia !== c.era, puxa: puxa?.i === c.i, volta: c.com === -1 }]} role="slider" aria-label="{c.nome}, {reais(c.valor)}" aria-valuemin={1} aria-valuemax={n} aria-valuenow={casa(c.dia, hoje) + 1}
        aria-valuetext="Sai {emDia(c.dia, hoje)}. {falta ? `Falta dinheiro ${emDia(falta.dia, hoje)}` : 'Não falta dinheiro'}" title="{c.nome}, {reais(c.valor)}, {emDia(c.dia, hoje)}. Puxe para mudar o dia"
        style:left="{c.cx - ALVO / 2}px" style:top="{PE + RAIA * c.k + (RAIA - ALVO) / 2}px" style:--r="{c.r}px"
        onpointerdown={(e) => pega(e, c)} onpointermove={leva} onpointerup={() => larga(c)} onpointercancel={() => (puxa = null)} onkeydown={(e) => tecla(e, c)}><i></i>{#if c.com}<span>{c.curto}</span>{/if}</button>
    {/each}
  {/if}
</div>

<style>
  .agua {
    position: relative;
    contain: inline-size;
    min-width: 0;
    user-select: none;
  }
  .toque {
    position: absolute;
    inset: 0 0 auto;
    height: 222px;
    border-radius: var(--r);
    cursor: pointer;
    touch-action: pan-y;
  }
  svg {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }
  .sobe {
    animation: sobe 900ms var(--curva) backwards;
  }
  @keyframes sobe {
    from {
      /* Zero exato, num desenho, some de vez no navegador do Android. */
      transform: scaleY(0.01);
    }
  }
  text {
    fill: var(--tinta-3);
    font: 500 11.5px Inter, sans-serif;
  }
  .marca {
    font-size: 11px;
    paint-order: stroke;
    stroke: var(--papel);
    stroke-width: 3px;
  }
  .diz {
    position: absolute;
    top: -4px;
    padding: 2px 9px;
    border-radius: 7px;
    background: var(--tinta);
    color: var(--papel);
    font-size: 12.5px;
    white-space: nowrap;
    transform: translateX(-50%);
    pointer-events: none;
  }
  .diz b {
    font-weight: 600;
  }
  .conta {
    position: absolute;
    display: flex;
    align-items: center;
    gap: 2px;
    height: var(--alvo);
    padding: 0;
    border: 0;
    border-radius: var(--r-p);
    background: none;
    color: var(--tinta-2);
    font-size: 12px;
    white-space: nowrap;
    cursor: grab;
    touch-action: pan-y;
    transition: left 180ms var(--curva), top 220ms var(--curva);
  }
  .conta.volta {
    flex-direction: row-reverse;
    transform: translateX(calc(-100% + var(--alvo)));
  }
  .conta.puxa {
    z-index: 2;
    cursor: grabbing;
    transition: none;
  }
  /* A conta é uma gota de cinza. Mexida, ganha a cor da gota. */
  i {
    display: grid;
    flex: 0 0 var(--alvo);
    height: var(--alvo);
    place-items: center;
  }
  i::before {
    content: '';
    width: calc(var(--r) * 2);
    height: calc(var(--r) * 2);
    border: 2px solid var(--papel);
    border-radius: 50% 50% 50% 50% / 50%;
    border-top-left-radius: 2px;
    background: var(--tinta-2);
    rotate: 45deg;
    transition: scale 180ms var(--curva), background-color 180ms;
  }
  .conta:hover i::before,
  .conta:focus-visible i::before {
    scale: 1.15;
  }
  .puxa i::before {
    scale: 1.3;
  }
  .mexida i::before {
    background: var(--cor);
  }
  /* O nome fica junto da gota, que é menor que o alvo. */
  .conta span {
    margin-left: calc((var(--alvo) - 26px) / -2);
  }
  .volta span {
    margin: 0 calc((var(--alvo) - 26px) / -2) 0 0;
  }
  .conta:hover,
  .mexida {
    color: var(--tinta);
  }
  @media (prefers-reduced-motion: reduce) {
    .conta,
    i::before {
      transition: none;
    }
  }
</style>
