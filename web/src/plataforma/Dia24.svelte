<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { le, recado } from '../nucleo/api';
  import { alta, diaCurto, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { deTempos } from '../pecas/novas/tempos.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { fala, lugar, milhar, mudou, PERIODOS, type Medidas, type Periodo } from './console';
  import { FUSO } from './dados';
  import { inteira, pedacoDe, tempoDe, type Fato, type Medida } from './sistema';

  /**
   * O tempo passando, da última hora ao último mês. O que a equipe mudou cai como gota em cima da hora em que
   * mudou: se algo piorou logo depois, dá para ver. Passar, tocar ou andar com as setas conta cada pedaço, e
   * Enter ou um toque abre os registros daquele pedaço.
   */
  const { planos }: { planos: Plano[] } = $props();
  let periodo = $state<Periodo>('24h');
  let s = $state.raw<Medidas | null>(null);
  let erro = $state('');
  let m = $state<Medida>('pedidos');
  let em = $state<number | null>(null);
  let caixa = $state<HTMLDivElement>();
  const olha = async (): Promise<void> => {
    const p = periodo;
    try {
      const v = await le<Medidas>(`/plataforma/medidas?periodo=${p}`);
      // Trocou de período enquanto a resposta vinha: a velha não entra.
      if (p === periodo) [s, erro] = [v, ''];
    } catch (e) {
      erro = recado(e);
    }
  };
  deTempos(olha, 30_000);
  const N = $derived(s?.pedacos ?? 288);
  const passo = $derived((s?.passo_s ?? 300) * 1000);
  const v = $derived(inteira(s?.linha ?? [], N));
  const topo = $derived(Math.max(1, ...v.map((t) => t[m])));
  const falhou = $derived(m === 'pedidos');
  const fatos = $derived.by(() => {
    const g = new Map<number, Fato[]>();
    for (const f of s?.fatos ?? []) {
      const i = pedacoDe(f.quando, s!.agora, N, passo);
      if (i !== null) g.set(i, [...(g.get(i) ?? []), f]);
    }
    return [...g].map(([i, f]) => ({ i, f }));
  });
  const horaDo = (i: number): number => Date.parse(s?.agora ?? '') - (N - i) * passo;
  const rotulo = (t: number, curto = false): string => (periodo === '1h' || periodo === '24h' ? horaDe(t, FUSO) : curto ? diaCurto(partes(t, FUSO).dia) : `${diaCurto(partes(t, FUSO).dia)}, ${horaDe(t, FUSO)}`);
  /** Marcos redondos pelo relógio de quem olha: dez minutos, três horas, um dia ou cinco. */
  const marcos = $derived.by(() => {
    if (!s) return [];
    const vao = { '1h': 600_000, '24h': 10_800_000, '7d': 86_400_000, '30d': 432_000_000 }[periodo];
    const [ate, de] = [Date.parse(s.agora), Date.parse(s.agora) - N * passo];
    const meia = ate - partes(ate, FUSO).min * 60_000 - (ate % 60_000);
    const l: { x: number; t: string }[] = [];
    for (let t = meia + 86_400_000; t > de; t -= vao) if (t < ate) l.unshift({ x: ((t - de) / (ate - de)) * 100, t: periodo === '24h' ? `${Number(horaDe(t, FUSO).slice(0, 2))}h` : rotulo(t, true) });
    return l;
  });
  const x = (i: number): number => ((i - 0.5) / N) * 100;
  const conto = (n: number, um: string, mais: string): string => `${n.toLocaleString('pt-BR')} ${n === 1 ? um : mais}`;
  const DIZ: Record<Medida, (n: number) => string> = { pedidos: (n) => conto(n, 'pedido', 'pedidos'), falhas: (n) => conto(n, 'falha', 'falhas'), p95_ms: tempoDe, telas: (n) => plural(n, 'tela aberta', 'telas abertas') };
  const ponto = $derived(em === null ? null : v[em - 1]!);
  const perto = $derived(Math.max(1, Math.round(N / 140)));
  const doPonto = $derived(em === null ? [] : fatos.filter((f) => Math.abs(f.i - em!) <= perto).flatMap((f) => f.f));
  function segue(e: PointerEvent): void {
    const r = caixa!.getBoundingClientRect();
    em = Math.max(1, Math.min(N, Math.ceil(((e.clientX - r.x) / r.width) * N)));
  }
  const registros = (i: number): void => void (location.hash = lugar('registros', { de: new Date(horaDo(i) - passo).toISOString(), ate: new Date(horaDo(i)).toISOString() }));
  function anda(e: KeyboardEvent): void {
    if (e.key === 'Enter' && em !== null) return registros(em);
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    em = Math.max(1, Math.min(N, (em ?? N) + d * (e.shiftKey ? 12 : 1)));
  }
  const total = $derived(v.reduce((t, a) => ({ p: t.p + a.pedidos, f: t.f + a.falhas, r: t.r + a.recusas }), { p: 0, f: 0, r: 0 }));
  const compara = $derived(s ? mudou(s.antes.pedidos, total.p) : null);
</script>

<section aria-label="O movimento no tempo">
  <header><span class="cresce"><h3>Movimento</h3><span class="apoio">{milhar(total.p)} pedidos, {total.f ? plural(total.f, 'falha', 'falhas') : 'nenhuma falha'}{total.r ? `, ${plural(total.r, 'recusado', 'recusados')} por lotação` : ''}{compara && compara.d ? `. ${Math.abs(compara.d)}% ${compara.d > 0 ? 'a mais' : 'a menos'} que no período de antes` : ''}</span></span><Segmento nome="O que mostrar" opcoes={[{ v: 'pedidos', t: 'Pedidos' }, { v: 'falhas', t: 'Falhas' }, { v: 'p95_ms', t: 'Tempo' }, { v: 'telas', t: 'Telas' }]} valor={m} onmuda={(k) => (m = k)} /><Segmento nome="Período" opcoes={PERIODOS} valor={periodo} onmuda={(k) => ((periodo = k), (em = null), void olha())} /></header>
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={olha}>Tentar de novo</button></p>{/if}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
  <div bind:this={caixa} class="dia" role="img" tabindex="0" aria-label="Pico de {DIZ[m](topo)}. Use as setas para andar no tempo e Enter para abrir os registros." onpointermove={segue} onpointerdown={segue} onpointerleave={() => (em = null)} onblur={() => (em = null)} onclick={() => em !== null && registros(em)} onkeydown={anda}>
    <small class="topo">{DIZ[m](topo)}</small>
    <svg viewBox="0 0 {N} 100" preserveAspectRatio="none" aria-hidden="true">
      {#each v as t (t.i)}
        {const h = $derived((t[m] / topo) * 100)}
        {const f = $derived(falhou && t.falhas ? Math.max(3, (t.falhas / topo) * 100) : 0)}
        {#if h}<rect class={{ falha: m === 'falhas', vez: t.i === em, agora: t.i === N }} x={t.i - 0.9} y={100 - Math.max(1.5, h)} width="0.8" height={Math.max(1.5, h)} />{/if}
        {#if f}<rect class="falha" x={t.i - 0.9} y={100 - f} width="0.8" height={f} />{/if}
      {/each}
    </svg>
    {#each fatos as f (f.i)}<i class={['gota', { vez: em !== null && Math.abs(f.i - em) <= perto }]} style:left="{x(f.i)}%"></i>{/each}
    {#if em !== null && ponto && s}
      <span class="fio" style:left="{x(em)}%"></span>
      <div class={['conta', { volta: em > N * 0.6 }]} style:left="{x(em)}%"><b>{rotulo(horaDo(em) - passo)} às {horaDe(horaDo(em), FUSO)}</b><span>{DIZ.pedidos(ponto.pedidos)}{ponto.falhas ? `, ${DIZ.falhas(ponto.falhas)}` : ''}</span>{#if ponto.recusas}<span class="ruim">{plural(ponto.recusas, 'recusado', 'recusados')} por lotação</span>{/if}<span>{ponto.pedidos ? `Resposta em até ${tempoDe(ponto.p95_ms)}, ` : ''}{DIZ.telas(ponto.telas)}</span>{#each doPonto.slice(0, 4) as f (f.quando + f.acao + JSON.stringify(f.detalhe))}<span class="fato">{alta(fala(f, planos))}</span>{/each}<span class="apoio">Tocar abre os registros</span></div>
    {/if}
  </div>
  <div class="horas" aria-hidden="true">{#each marcos as h (h.x)}<span style:left="{h.x}%">{h.t}</span>{/each}</div>
  {#if s?.fatos.length}<p class="apoio"><i class="gota"></i>marca o que a equipe mudou naquela hora.</p>{/if}
  <ul class="so-leitor">{#each s?.fatos ?? [] as f, i (i)}<li>{rotulo(Date.parse(f.quando))}: {fala(f, planos)}</li>{/each}</ul>
</section>


<style>
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    margin-bottom: 10px;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
  }
  header .cresce {
    min-width: 220px;
  }
  .dia {
    position: relative;
    height: 190px;
    padding-top: 30px;
    border-bottom: 1px solid var(--linha-forte);
    background: linear-gradient(var(--linha), var(--linha)) 0 30px / 100% 1px no-repeat;
    cursor: crosshair;
    touch-action: pan-y;
  }
  svg {
    display: block;
    width: 100%;
    height: 100%;
  }
  rect {
    fill: #b9babb;
  }
  .falha {
    fill: var(--critico);
  }
  .agora {
    fill: var(--cor);
  }
  .vez {
    fill: var(--tinta);
  }
  .topo {
    position: absolute;
    z-index: 1;
    top: 33px;
    left: 0;
    padding-right: 6px;
    background: #fff;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .gota {
    display: inline-block;
    width: 11px;
    height: 11px;
    border-radius: 0 50% 50%;
    background: var(--cor);
    box-shadow: 0 0 0 2px #fff;
    rotate: 45deg;
    transition: scale 200ms var(--curva);
  }
  .dia .gota {
    position: absolute;
    top: 9px;
    margin-left: -5.5px;
  }
  .dia .gota.vez {
    scale: 1.5;
  }
  p .gota {
    margin-right: 9px;
    vertical-align: -1px;
  }
  .fio {
    position: absolute;
    top: 24px;
    bottom: 0;
    width: 1px;
    background: var(--tinta);
    pointer-events: none;
  }
  .conta {
    position: absolute;
    z-index: 3;
    top: 34px;
    display: grid;
    gap: 2px;
    width: max-content;
    max-width: min(320px, 60vw);
    margin-left: 10px;
    padding: 10px 12px;
    border-radius: var(--r);
    background: #fff;
    box-shadow: var(--sombra);
    font-size: 13px;
    pointer-events: none;
  }
  .volta {
    margin-left: -10px;
    translate: -100% 0;
  }
  .conta b {
    font-weight: 600;
  }
  .ruim {
    color: var(--critico);
  }
  .fato {
    margin-top: 4px;
    padding-top: 6px;
    border-top: 1px solid var(--linha);
  }
  .horas {
    position: relative;
    height: 22px;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .horas span {
    position: absolute;
    top: 4px;
    translate: -50% 0;
  }
  @media (max-width: 760px) {
    .horas span:nth-child(even) {
      display: none;
    }
    .dia {
      height: 160px;
    }
  }
</style>
