<script lang="ts">
  import { cubicOut } from 'svelte/easing';
  import { prefersReducedMotion, Tween } from 'svelte/motion';
  import { comSinal, reais } from '../nucleo/dinheiro';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaDaSemana, diaLongo } from '../nucleo/tempo';
  import type { Dia } from '../nucleo/tipos';
  import { curva, type DiaDoRio } from './rio';

  /**
   * O mês como um rio. A altura da água é o que sobrou desde o dia 1; depois de hoje é previsão, em listras.
   * Embaixo, o que entrou sobe e o que saiu desce, dia a dia. É um controle só: arrastar ou setas mudam o dia,
   * e o leitor de tela ouve o dia inteiro em palavras.
   */
  const { v, dia, onmuda }: { v: DiaDoRio[]; dia: Dia; onmuda: (d: Dia) => void } = $props();
  /** Zero até a tela medir: desenhar antes disso, largo demais, empurrava a página inteira no celular. */
  let w = $state(0);
  const id = $props.id();
  const AGUA = 104;
  const EIXO = 142;
  const BARRA = 24;
  const i = $derived(Math.max(0, v.findIndex((x) => x.dia === dia)));
  const c = $derived(v[i]!);
  const passo = $derived(w / Math.max(1, v.length));
  const x = (n: number): number => passo * (n + 0.5);
  const teto = $derived(Math.max(1, ...v.map((d) => d.acumulado)));
  const piso = $derived(Math.min(0, ...v.map((d) => d.acumulado)));
  const y = (q: number): number => 36 + ((teto - q) / (teto - piso)) * (AGUA - 36);
  const maior = $derived(Math.max(1, ...v.map((d) => Math.max(d.entrou + d.a_entrar, d.saiu + d.a_sair))));
  const alto = (q: number): number => (q ? Math.max(3, (q / maior) * BARRA) : 0);
  const corte = $derived.by(() => { const n = v.findIndex((d) => d.previsto); return n < 0 ? v.length : n; });
  const pontos = $derived(v.map((d, n) => ({ x: x(n), y: y(d.acumulado) })));
  const feito = $derived(pontos.slice(0, corte));
  // A previsão começa em cima de hoje, senão a água teria um buraco.
  const vem = $derived(corte < v.length ? pontos.slice(Math.max(0, corte - 1)) : []);
  const fecha = (p: typeof pontos, de = p[0]?.x ?? 0): string => (p.length ? `${curva(p)}L${p.at(-1)!.x} ${y(0)}L${de} ${y(0)}Z` : '');
  const boia = new Tween({ x: 0, y: 0 }, { duration: 260, easing: cubicOut });
  let nasceu = false;
  $effect(() => {
    void boia.set({ x: x(i), y: y(c.acumulado) }, { duration: nasceu && !prefersReducedMotion.current ? 260 : 0 });
    nasceu = w > 0;
  });
  const diz = $derived.by(() => {
    const p = [c.entrou && `entrou ${reais(c.entrou)}`, c.saiu && `saiu ${reais(c.saiu)}`, c.a_entrar && `falta entrar ${reais(c.a_entrar)}`, c.a_sair && `falta sair ${reais(c.a_sair)}`].filter(Boolean);
    return `${diaLongo(c.dia)}: ${p.length ? p.join(', ') : 'nada neste dia'}. ${c.previsto ? 'Pela previsão, sobram' : 'Sobram no mês até aqui'} ${comSinal(c.acumulado).replace('+ ', '')}`;
  });
  function anda(e: KeyboardEvent): void {
    const d = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1, PageUp: 7, PageDown: -7, Home: -99, End: 99 }[e.key];
    if (!d) return;
    e.preventDefault();
    onmuda(v[Math.max(0, Math.min(v.length - 1, i + d))]!.dia);
  }
  let puxa = false;
  function toca(e: PointerEvent): void {
    const r = (e.currentTarget as Element).getBoundingClientRect();
    const d = v[Math.max(0, Math.min(v.length - 1, Math.floor((e.clientX - r.x) / passo)))]!.dia;
    if (d !== dia) onmuda(d);
  }
  const meio = $derived(Math.max(88, Math.min(w - 88, boia.current.x)));
</script>

<div class="rio" bind:clientWidth={w}>
  <div
    class="toque" role="slider" tabindex="0" aria-label="Dia do mês" aria-valuemin={1} aria-valuemax={v.length} aria-valuenow={i + 1} aria-valuetext={diz} onkeydown={anda}
    onpointerdown={(e) => { puxa = true; e.currentTarget.setPointerCapture(e.pointerId); toca(e); }} onpointermove={(e) => puxa && toca(e)} onpointerup={() => (puxa = false)} onpointercancel={() => (puxa = false)}
  >
    {#if w}<svg width={w} height="196" aria-hidden="true">
      <defs>
        <pattern id="{id}p" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="7" height="7" fill="var(--suave)" /><rect width="3" height="7" fill="color-mix(in srgb, var(--cor) 24%, var(--papel))" /></pattern>
        <pattern id="{id}s" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="6" height="6" fill="var(--papel)" /><rect width="2.5" height="6" fill="var(--tinta-3)" /></pattern>
      </defs>
      {#each v as d, n (d.dia)}{#if diaDaSemana(d.dia) % 6 === 0}<rect x={passo * n} y="26" width={passo} height="146" fill="var(--nevoa)" />{/if}{/each}
      <rect class="aqui" x={passo * i + 1} y="26" width={Math.max(0, passo - 2)} height="164" rx="7" />
      <g class="agua">
        <path d={fecha(vem)} fill="url(#{id}p)" />
        <path d={fecha(feito, 0) } fill="color-mix(in srgb, var(--cor) 30%, var(--papel))" />
        <path d={curva(vem)} fill="none" stroke="var(--cor)" stroke-width="2.5" stroke-dasharray="2 6" stroke-linecap="round" />
        <path d={curva(feito)} fill="none" stroke="var(--cor)" stroke-width="3" stroke-linecap="round" />
      </g>
      <line x1="0" x2={w} y1={y(0)} y2={y(0)} stroke="var(--linha-forte)" />
      <line x1="0" x2={w} y1={EIXO} y2={EIXO} stroke="var(--linha-forte)" />
      {#each v as d, n (d.dia)}
        {const l = $derived(Math.min(16, passo * 0.56))}
        {const e = $derived(alto(d.entrou))}
        {const s = $derived(alto(d.saiu))}
        <g transform="translate({x(n) - l / 2} 0)">
          {#if e}<rect y={EIXO - e} width={l} height={e} rx="3" fill="var(--cor)" />{/if}
          {#if d.a_entrar}<rect y={EIXO - e - alto(d.a_entrar)} width={l} height={alto(d.a_entrar)} rx="3" fill="url(#{id}p)" stroke="var(--cor)" stroke-width="1" />{/if}
          {#if s}<rect y={EIXO} width={l} height={s} rx="3" fill="var(--tinta-2)" />{/if}
          {#if d.a_sair}<rect y={EIXO + s} width={l} height={alto(d.a_sair)} rx="3" fill="url(#{id}s)" stroke="var(--tinta-2)" stroke-width="1" />{/if}
        </g>
        {#if passo > 22 || n === i || (n + 1) % 5 === 0 || n === 0}{#if passo > 22 || n === i || Math.abs(n - i) > 1}<text class={{ n: n === i }} x={x(n)} y="186" text-anchor="middle">{n + 1}</text>{/if}{/if}
      {/each}
      {#if corte > 0 && corte < v.length}<line x1={passo * corte} x2={passo * corte} y1="26" y2="172" stroke="var(--tinta)" stroke-width="1" stroke-dasharray="3 4" />{/if}
      <path class="gota" transform="translate({boia.current.x} {boia.current.y - 3}) rotate(-45)" d="M-7 -7H4A7 7 0 1 1 -7 4Z" />
    </svg>
    <span class="diz" style:left="{meio}px" aria-hidden="true"><b>{comSinal(c.acumulado).replace('+ ', '')}</b> {c.dia === sessao.hoje ? 'até hoje' : c.previsto ? `previsto em ${diaCurto(c.dia)}` : `até ${diaCurto(c.dia)}`}</span>{/if}
  </div>
  <p class="so-leitor">{alta(diz)}</p>
</div>

<style>
  .rio {
    /* O desenho segue a caixa, nunca o contrário: sem isto, virar o aparelho deixava a tela larga. */
    contain: inline-size;
    min-width: 0;
  }
  .toque {
    position: relative;
    height: 196px;
    border-radius: var(--r);
    cursor: ew-resize;
    touch-action: pan-y;
    user-select: none;
  }
  svg {
    /* Camada própria: sem ela, há placa de vídeo que repete atrás do desenho um pedaço de outra parte da tela. */
    will-change: transform;
    position: absolute;
    left: 0;
    top: 0;
  }
  .agua {
    animation: sobe-agua 1000ms var(--curva) backwards;
    transform-origin: 0 104px;
  }
  /* Com o movimento desligado, a água já aparece pronta. */
  @media (prefers-reduced-motion: reduce) {
    .agua {
      animation: none;
    }
  }
  @keyframes sobe-agua {
    from {
      /* Zero exato, num desenho, some de vez no navegador do Android. */
      transform: scaleY(0.01);
    }
  }
  .aqui {
    fill: var(--suave);
  }
  text {
    fill: var(--tinta-3);
    font: 500 11.5px Inter, sans-serif;
  }
  .n {
    fill: var(--tinta);
    font-weight: 700;
  }
  .gota {
    fill: var(--ambar);
    stroke: var(--papel);
    stroke-width: 2.5;
  }
  .diz {
    position: absolute;
    top: 0;
    padding: 2px 9px;
    border-radius: 7px;
    background: var(--tinta);
    color: var(--papel);
    font-size: 12.5px;
    white-space: nowrap;
    transform: translateX(-50%);
    pointer-events: none;
  }
  b {
    font-weight: 600;
  }
</style>
