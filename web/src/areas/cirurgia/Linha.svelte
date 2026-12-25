<script lang="ts">
  import { sessao } from '../../nucleo/sessao.svelte';
  import { horaDe } from '../../nucleo/tempo';
  import { escreve } from '../numero';
  import { dizPonto, escala, janela, MEDIDAS, riscos, type Cirurgia, type Ponto } from './regra';

  /**
   * A linha da anestesia: uma faixa por medida, todas no mesmo tempo, e em cima os remédios e os eventos. O traço âmbar é
   * o agora e anda com o relógio. Passar o dedo ou o mouse para num instante e diz tudo o que havia nele.
   */
  const { c, linha, agora }: { c: Cirurgia; linha: Ponto[]; agora: number } = $props();
  let largura = $state(0);
  let vez = $state<number | null>(null);
  const ALTO = $derived(largura < 520 ? 64 : 48), NOME = $derived(largura < 520 ? 0 : 104), VALOR = $derived(largura < 520 ? 0 : 74);
  const w = $derived(Math.max(120, largura - NOME - VALOR));
  const j = $derived(janela(c, linha, Math.floor(agora / 60_000) * 60_000));
  const x = (t: number): number => ((t - j.de) / (j.ate - j.de)) * w;
  const regua = $derived(riscos(j.de, j.ate, w, sessao.fuso));
  const faixas = $derived(MEDIDAS.map((m) => {
    const p = linha.filter((q) => typeof q[m.k] === 'number').map((q) => ({ t: Date.parse(q.quando), v: q[m.k]!, preso: q.preso, id: q.id }));
    const e = p.length ? escala(p.map((q) => q.v), m.folga) : { a: 0, b: 1 };
    return { ...m, p, y: (v: number): number => ALTO - 9 - ((v - e.a) / (e.b - e.a)) * 30 };
  }).filter((f) => f.p.length));
  const marcas = $derived(linha.filter((p) => p.tipo !== 'medida').map((p) => ({ p, t: Date.parse(p.quando) })));
  /** O remédio leva número, como no papel: a legenda é a lista embaixo. */
  const numeros = $derived(new Map(linha.filter((p) => p.tipo === 'remedio').map((p, i) => [p.id, i + 1])));
  const instantes = $derived([...new Set(linha.map((p) => Date.parse(p.quando)))]);
  const parado = $derived(vez === null ? null : { t: vez, l: linha.filter((p) => Date.parse(p.quando) === vez) });
  let area = $state<SVGSVGElement>();
  function aponta(e: PointerEvent): void {
    if (!instantes.length) return;
    const t = j.de + ((e.clientX - area!.getBoundingClientRect().left) / w) * (j.ate - j.de);
    vez = instantes.reduce((a, b) => (Math.abs(b - t) < Math.abs(a - t) ? b : a));
  }
  function anda(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (e.key === 'Escape' && vez !== null) return void (e.stopPropagation(), (vez = null));
    if (!d || !instantes.length) return;
    e.preventDefault();
    const i = vez === null ? (d > 0 ? -1 : instantes.length) : instantes.indexOf(vez);
    vez = instantes[Math.max(0, Math.min(instantes.length - 1, i + d))]!;
  }
  const TOPO = 34, PE = 22;
  const alto = $derived(TOPO + Math.max(1, faixas.length) * ALTO + PE);
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="linha-viva" bind:clientWidth={largura} role="group" aria-label="Linha da anestesia, {linha.length} anotações. Use as setas para andar" tabindex="0" onkeydown={anda} onblur={() => (vez = null)}>
  {#if largura}
    {#if NOME}<div class="nomes" style:width="{NOME}px" style:padding-top="{TOPO}px">{#each faixas as f (f.k)}<span style:height="{ALTO}px"><b>{f.nome}</b><small>{f.un}</small></span>{/each}</div>{/if}
    <div class="tela" style:width="{w}px">
      <svg bind:this={area} width={w} height={alto} viewBox="0 0 {w} {alto}" aria-hidden="true" onpointermove={aponta} onpointerdown={aponta} onpointerleave={(e) => e.pointerType === 'mouse' && (vez = null)}>
        <rect width={w} height={alto} fill="transparent" />
        {#each regua as r (r.t)}<line class="risco" x1={x(r.t)} x2={x(r.t)} y1={TOPO} y2={alto - PE} /><text class="hora" x={x(r.t)} y={alto - 6} text-anchor={x(r.t) < 16 ? 'start' : x(r.t) > w - 16 ? 'end' : 'middle'}>{r.diz}</text>{/each}
        {#each faixas as f, i (f.k)}<g transform="translate(0 {TOPO + i * ALTO})">
          <line class="base" x1="0" x2={w} y1={ALTO - 0.5} y2={ALTO - 0.5} />
          <polyline points={f.p.map((q) => `${x(q.t)},${f.y(q.v)}`).join(' ')} />
          {#each f.p as q, n (q.id)}<circle class={{ preso: q.preso, ultima: n === f.p.length - 1 && !c.encerrada, vez: q.t === vez }} cx={x(q.t)} cy={f.y(q.v)} r={n === f.p.length - 1 || q.t === vez ? 4.5 : 3} />{/each}
          {#if !NOME}<text class="dentro" x="2" y="15">{f.nome} <tspan>{escreve(f.p.at(-1)!.v, 1)} {f.un}</tspan></text>{/if}
        </g>{/each}
        {#each marcas as m (m.p.id)}{#if m.p.tipo === 'remedio'}<g class={{ vez: m.t === vez }} transform="translate({x(m.t)} 0)"><line class="fio" y1="20" y2={alto - PE} /><rect class="rem" x="-9" y="2" width="18" height="18" rx="6" /><text class="num" y="15" text-anchor="middle">{numeros.get(m.p.id)}</text></g>{:else}<path class={['ev', { vez: m.t === vez }]} d="M{x(m.t)} 24v{alto - PE - 24}" /><circle class="evc" cx={x(m.t)} cy="25" r="3" />{/if}{/each}
        {#if vez !== null}<line class="mira" x1={x(vez)} x2={x(vez)} y1={TOPO} y2={alto - PE} />{/if}
      </svg>
      {#if !c.encerrada}<i class="agora" style:transform="translateX({x(Math.min(agora, j.ate))}px)" style:height="{alto - PE}px"></i>{/if}
      {#if !linha.length}<p class="vazio apoio">Cada medida vira um ponto aqui, na hora em que você anota.</p>{/if}
      {#if parado}<div class={['diz', { fim: x(parado.t) > w * 0.55 }]} style:left="{x(parado.t)}px" role="status"><b>{horaDe(parado.t, sessao.fuso)}</b>{#each parado.l as p (p.id)}{#if p.tipo === 'medida'}<ul>{#each MEDIDAS.filter((m) => typeof p[m.k] === 'number') as m (m.k)}<li><span>{m.nome}</span><b>{escreve(p[m.k], 1)}</b></li>{/each}</ul>{:else}<p>{dizPonto(p)}</p>{/if}{/each}</div>{/if}
    </div>
    {#if VALOR}<div class="valores" style:width="{VALOR}px" style:padding-top="{TOPO}px">{#each faixas as f (f.k)}<span style:height="{ALTO}px"><b>{escreve(f.p.at(-1)!.v, 1)}</b></span>{/each}</div>{/if}
  {/if}
</div>

<style>
  .linha-viva {
    display: flex;
    min-height: 104px;
    border-radius: var(--r-p);
    touch-action: pan-y;
    user-select: none;
  }
  .nomes,
  .valores {
    flex: none;
  }
  .nomes span,
  .valores span {
    display: grid;
    align-content: center;
  }
  .nomes b {
    font-size: 13px;
    font-weight: 550;
    line-height: 1.2;
  }
  .nomes small {
    color: var(--tinta-3);
    font-size: 12px;
  }
  .valores span {
    justify-items: end;
  }
  .valores b {
    font-size: 19px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .tela {
    position: relative;
  }
  svg {
    overflow: visible;
    cursor: crosshair;
  }
  .risco,
  .base {
    stroke: var(--linha);
  }
  .hora {
    fill: var(--tinta-3);
    font-size: 12px;
  }
  polyline {
    fill: none;
    stroke: var(--tinta-2);
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  circle {
    fill: var(--tinta-2);
    stroke: var(--papel);
    stroke-width: 2;
  }
  .ultima {
    fill: var(--cor);
  }
  .preso {
    fill: var(--papel);
    stroke: var(--tinta-3);
    stroke-dasharray: 2 1.5;
  }
  circle.vez {
    fill: var(--tinta);
  }
  .dentro {
    fill: var(--tinta-2);
    font-size: 12px;
    paint-order: stroke;
    stroke: var(--papel);
    stroke-width: 4px;
  }
  .dentro tspan {
    fill: var(--tinta);
    font-weight: 600;
  }
  .fio,
  .ev {
    stroke: var(--linha-forte);
    stroke-dasharray: 2 4;
  }
  .rem {
    fill: var(--bandeja);
    stroke: var(--linha-forte);
  }
  g.vez .rem {
    fill: var(--suave);
    stroke: var(--cor);
  }
  .num {
    fill: var(--tinta);
    font-size: 12px;
    font-weight: 600;
  }
  .evc {
    stroke: var(--papel);
    fill: var(--tinta-3);
  }
  .mira {
    stroke: var(--tinta);
  }
  .agora {
    position: absolute;
    top: 0;
    left: -1px;
    width: 2px;
    border-radius: 2px;
    background: var(--cor);
    pointer-events: none;
    transition: transform 1s linear;
  }
  .vazio {
    position: absolute;
    inset: 40px 12px auto;
    text-align: center;
  }
  .diz {
    position: absolute;
    top: 26px;
    z-index: 3;
    width: max-content;
    max-width: 230px;
    margin-left: 12px;
    padding: 8px 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    background: var(--papel);
    box-shadow: var(--sombra);
    font-size: 13px;
    pointer-events: none;
  }
  .diz.fim {
    margin-left: -12px;
    transform: translateX(-100%);
  }
  .diz li {
    display: flex;
    justify-content: space-between;
    gap: 18px;
    color: var(--tinta-2);
  }
  .diz b {
    color: var(--tinta);
    font-weight: 600;
  }
</style>
