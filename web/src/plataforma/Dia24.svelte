<script lang="ts">
  import type { Plano } from '../gestao/tipos';
  import { alta, horaDe } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import Segmento from '../pecas/Segmento.svelte';
  import { conta, FUSO } from './dados';
  import { inteira, pedacoDe, PEDACOS, tempoDe, type Fato, type Medida, type Sistema } from './sistema';

  /**
   * As últimas 24 horas, de cinco em cinco minutos. O que a equipe mudou cai como gota em cima da hora em que
   * mudou: se algo piorou logo depois, dá para ver. Passar, tocar ou andar com as setas conta cada pedaço.
   */
  const { s, planos }: { s: Sistema; planos: Plano[] } = $props();
  let m = $state<Medida>('pedidos');
  let em = $state<number | null>(null);
  let caixa: HTMLDivElement;
  const v = $derived(inteira(s.linha));
  const topo = $derived(Math.max(1, ...v.map((t) => t[m])));
  const falhou = $derived(m === 'pedidos');
  const fatos = $derived.by(() => {
    const g = new Map<number, Fato[]>();
    for (const f of s.fatos) {
      const i = pedacoDe(f.quando, s.agora);
      if (i !== null) g.set(i, [...(g.get(i) ?? []), f]);
    }
    return [...g].map(([i, f]) => ({ i, f }));
  });
  const horaDo = (i: number): number => Date.parse(s.agora) - (PEDACOS - i) * 300_000;
  /** De três em três horas cheias, pelo relógio de quem olha. */
  const marcos = $derived(v.filter((t) => { const h = horaDe(horaDo(t.i), FUSO); return Number(h.slice(0, 2)) % 3 === 0 && Number(h.slice(3)) < 5; }).map((t) => ({ i: t.i, h: `${Number(horaDe(horaDo(t.i), FUSO).slice(0, 2))}h` })));
  const x = (i: number): number => ((i - 0.5) / PEDACOS) * 100;
  const conto = (n: number, um: string, mais: string): string => `${n.toLocaleString('pt-BR')} ${n === 1 ? um : mais}`;
  const DIZ: Record<Medida, (n: number) => string> = { pedidos: (n) => conto(n, 'pedido', 'pedidos'), falhas: (n) => conto(n, 'falha', 'falhas'), p95_ms: tempoDe, telas: (n) => plural(n, 'tela aberta', 'telas abertas') };
  const ponto = $derived(em === null ? null : v[em - 1]!);
  const doPonto = $derived(em === null ? [] : fatos.filter((f) => Math.abs(f.i - em!) <= 2).flatMap((f) => f.f));
  const fala = (f: Fato): string => (f.acao === 'subiu_versao' ? `Versão ${String(f.detalhe.versao).slice(0, 12)} entrou no ar` : `${f.quem ?? 'O servidor'} ${conta({ id: '', quando: f.quando, acao: f.acao, quem: f.quem, clinica: f.clinica ? { id: '', nome: f.clinica } : null, detalhe: f.detalhe }, planos)}${f.clinica ? `, em ${f.clinica}` : ''}`);
  function segue(e: PointerEvent): void {
    const r = caixa.getBoundingClientRect();
    em = Math.max(1, Math.min(PEDACOS, Math.ceil(((e.clientX - r.x) / r.width) * PEDACOS)));
  }
  function anda(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    em = Math.max(1, Math.min(PEDACOS, (em ?? PEDACOS) + d * (e.shiftKey ? 12 : 1)));
  }
  const total = $derived(v.reduce((t, a) => ({ p: t.p + a.pedidos, f: t.f + a.falhas, r: t.r + a.recusas }), { p: 0, f: 0, r: 0 }));
</script>

<section aria-label="Últimas 24 horas">
  <header><h3>Últimas 24 horas</h3><span class="apoio cresce">{total.p.toLocaleString('pt-BR')} pedidos, {total.f ? plural(total.f, 'falha', 'falhas') : 'nenhuma falha'}{total.r ? `, ${total.r} recusados por lotação` : ''}</span><Segmento nome="O que mostrar" opcoes={[{ v: 'pedidos', t: 'Movimento' }, { v: 'falhas', t: 'Falhas' }, { v: 'p95_ms', t: 'Tempo' }, { v: 'telas', t: 'Telas' }]} valor={m} onmuda={(k) => (m = k)} /></header>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div bind:this={caixa} class="dia" role="img" tabindex="0" aria-label="Pico de {DIZ[m](topo)} em cinco minutos. Use as setas para andar no tempo." onpointermove={segue} onpointerdown={segue} onpointerleave={() => (em = null)} onblur={() => (em = null)} onkeydown={anda}>
    <small class="topo">{DIZ[m](topo)}</small>
    <svg viewBox="0 0 {PEDACOS} 100" preserveAspectRatio="none" aria-hidden="true">
      {#each v as t (t.i)}
        {const h = $derived((t[m] / topo) * 100)}
        {const f = $derived(falhou && t.falhas ? Math.max(3, (t.falhas / topo) * 100) : 0)}
        {#if h}<rect class={{ falha: m === 'falhas', vez: t.i === em, agora: t.i === PEDACOS }} x={t.i - 0.9} y={100 - Math.max(1.5, h)} width="0.8" height={Math.max(1.5, h)} />{/if}
        {#if f}<rect class="falha" x={t.i - 0.9} y={100 - f} width="0.8" height={f} />{/if}
      {/each}
    </svg>
    {#each fatos as f (f.i)}<i class={['gota', { vez: em !== null && Math.abs(f.i - em) <= 2 }]} style:left="{x(f.i)}%"></i>{/each}
    {#if em !== null && ponto}
      <span class="fio" style:left="{x(em)}%"></span>
      <div class={['conta', { volta: em > PEDACOS * 0.6 }]} style:left="{x(em)}%"><b>{horaDe(horaDo(em) - 300_000, FUSO)} às {horaDe(horaDo(em), FUSO)}</b><span>{DIZ.pedidos(ponto.pedidos)}{ponto.falhas ? `, ${DIZ.falhas(ponto.falhas)}` : ''}</span>{#if ponto.recusas}<span class="ruim">{plural(ponto.recusas, 'recusado', 'recusados')} por lotação</span>{/if}<span>{ponto.pedidos ? `Resposta em até ${tempoDe(ponto.p95_ms)}, ` : ''}{DIZ.telas(ponto.telas)}</span>{#each doPonto as f (f.quando + f.acao)}<span class="fato">{alta(fala(f))}</span>{/each}</div>
    {/if}
  </div>
  <div class="horas" aria-hidden="true">{#each marcos as h (h.i)}<span style:left="{x(h.i)}%">{h.h}</span>{/each}</div>
  {#if s.fatos.length}<p class="apoio"><i class="gota"></i>marca o que a equipe mudou naquela hora.</p>{/if}
  <ul class="so-leitor">{#each s.fatos as f (f.quando + f.acao + f.clinica)}<li>{horaDe(f.quando, FUSO)}: {fala(f)}</li>{/each}</ul>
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
