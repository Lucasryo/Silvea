<script lang="ts">
  import { le, recado } from '../../nucleo/api';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCurto, horaDe, partes, somaDias } from '../../nucleo/tempo';
  import type { Dia, Id, Instante } from '../../nucleo/tipos';
  import Osso from '../../pecas/novas/Osso.svelte';
  import { escreve } from '../numero';

  /** O tempo da pessoa numa linha só: quando veio, como as escalas andaram e o humor que ela marcou em casa. Mostra, e não conclui. */
  interface Entre {
    de: Dia; ate: Dia;
    sessoes: { quando: Instante; como: 'veio' | 'faltou' | 'desmarcou'; com: { id: Id; nome: string }; atendimento_id: Id | null }[];
    escalas: { ficha: string; nome: string; maximo: number; itens: { id: Id; quando: Instante; total: number; faixa: string }[] }[] | null;
    humor: { dia: Dia; media: number; vezes: number }[] | null;
  }
  const { paciente }: { paciente: Id } = $props();
  let dias = $state(90);
  let d = $state.raw<Entre | null>(null);
  let erro = $state('');
  let L = $state(640);
  let vez = $state<Dia | ''>('');
  $effect(() => {
    const n = dias;
    le<Entre>(`/pacientes/${paciente}/entre-sessoes?dias=${n}`).then((r) => n === dias && ((d = r), (erro = '')), (e) => (erro = recado(e)));
  });
  const COMO = { veio: 'Veio', faltou: 'Faltou', desmarcou: 'Desmarcou' };
  const dia = (q: Instante): Dia => partes(q, sessao.fuso).dia;
  const n = (x: Dia): number => Date.parse(`${x}T12:00:00Z`) / 864e5;
  const total = $derived(d ? Math.max(1, n(d.ate) - n(d.de)) : 1);
  const x = (q: Dia): number => 14 + ((n(q) - n(d!.de)) / total) * Math.max(1, L - 28);
  interface Faixa { nome: string; max: number; de: string; pontos: { dia: Dia; v: number; diz: string }[] }
  const faixas = $derived<Faixa[]>(!d ? [] : [
    ...(d.humor?.length ? [{ nome: 'Humor marcado em casa', max: 10, de: '0 a 10', pontos: d.humor.map((h) => ({ dia: h.dia, v: h.media, diz: `${escreve(h.media, 1)}${h.vezes > 1 ? `, média de ${h.vezes}` : ''}` })) }] : []),
    ...(d.escalas ?? []).filter((e) => e.itens.length).map((e) => ({ nome: e.nome, max: e.maximo, de: `0 a ${e.maximo}`, pontos: e.itens.map((i) => ({ dia: dia(i.quando), v: i.total, diz: `${i.total}, ${i.faixa.toLowerCase()}` })) })),
  ]);
  const A = 74;
  const y = (v: number, max: number): number => A - 8 - (v / max) * (A - 16);
  const linha = (f: Faixa): string => f.pontos.map((p, i) => `${i ? 'L' : 'M'}${x(p.dia).toFixed(1)} ${y(p.v, f.max).toFixed(1)}`).join('');
  /** O ponto de cada faixa mais perto do dia à vista, até uma semana antes ou depois. */
  const perto = (f: Faixa): Faixa['pontos'][number] | undefined => {
    if (!vez) return f.pontos.at(-1);
    const p = f.pontos.reduce((a, b) => (Math.abs(n(b.dia) - n(vez as Dia)) < Math.abs(n(a.dia) - n(vez as Dia)) ? b : a));
    return Math.abs(n(p.dia) - n(vez)) <= 7 ? p : undefined;
  };
  function anda(e: PointerEvent): void {
    const q = (e.clientX - (e.currentTarget as HTMLElement).getBoundingClientRect().left - 14) / Math.max(1, L - 28);
    vez = somaDias(d!.de, Math.round(Math.min(1, Math.max(0, q)) * total));
  }
  function tecla(e: KeyboardEvent): void {
    const k = { ArrowLeft: -1, ArrowRight: 1 }[e.key];
    if (!k) return;
    e.preventDefault();
    const v = somaDias(vez || d!.ate, k);
    if (v >= d!.de && v <= d!.ate) vez = v;
  }
  const daVez = $derived(d?.sessoes.find((s) => dia(s.quando) === vez));
  const conta = $derived(d ? (['veio', 'faltou', 'desmarcou'] as const).map((c) => [c, d!.sessoes.filter((s) => s.como === c).length] as const).filter(([, q]) => q) : []);
</script>

<header class="linha larga quebra"><h2>No tempo</h2><div class="linha quebra periodo" role="group" aria-label="Período">{#each [[90, '3 meses'], [180, '6 meses'], [365, '1 ano']] as const as [q, t] (q)}<button class="pilula" aria-pressed={dias === q} onclick={() => { dias = q; vez = ''; }}>{t}</button>{/each}</div></header>
{#if erro}<p class="erro" role="alert">{erro}</p>
{:else if !d}<Osso n={3} alto={74} />
{:else if !d.sessoes.length && !faixas.length}<p class="apoio">Nada neste período. As sessões, as escalas e o humor marcado no celular aparecem aqui, na mesma linha do tempo.</p>
{:else}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div class="grafico" role="group" tabindex="0" aria-label="Sessões, escalas e humor no tempo. As setas andam pelos dias." bind:clientWidth={L} onpointermove={anda} onpointerdown={anda} onpointerleave={() => (vez = '')} onkeydown={tecla}>
    {#each faixas as f (f.nome)}
      {const p = $derived(perto(f))}
      <p class="nome"><b>{f.nome}</b><span>{f.de}</span><output>{p ? `${diaCurto(p.dia)}: ${p.diz}` : ''}</output></p>
      <svg width={L} height={A} aria-hidden="true"><line x1="0" x2={L} y1={A - 8} y2={A - 8} /><line x1="0" x2={L} y1="8" y2="8" class="topo" /><path d={linha(f)} pathLength="1" />{#each f.pontos as q (q.dia + q.v)}<circle cx={x(q.dia)} cy={y(q.v, f.max)} r={q === p ? 5 : f.pontos.length > 40 ? 0 : 3} class={{ vez: q === p }} />{/each}</svg>
    {/each}
    <p class="nome"><b>Sessões</b><span>{conta.map(([c, q]) => `${COMO[c].toLowerCase()} ${q}`).join(', ')}</span><output>{daVez ? `${diaCurto(vez)}: ${COMO[daVez.como].toLowerCase()}, ${horaDe(daVez.quando, sessao.fuso)}` : ''}</output></p>
    <svg width={L} height="26" aria-hidden="true"><line x1="0" x2={L} y1="13" y2="13" />{#each d.sessoes as s (s.quando)}{const cx = $derived(x(dia(s.quando)))}{#if s.como === 'veio'}<circle {cx} cy="13" r="5" class="veio" />{:else if s.como === 'faltou'}<path class="falta" d="M{cx - 4} 9l8 8m0-8l-8 8" />{:else}<circle {cx} cy="13" r="4.5" class="vazio" />{/if}{/each}</svg>
    <p class="datas"><span>{diaCurto(d.de)}</span><span>{diaCurto(d.ate)}</span></p>
    {#if vez}<i class="fio" style:left="{x(vez)}px"></i>{/if}
  </div>
  <ul class="so-leitor">{#each d.sessoes as s (s.quando)}<li>{diaCurto(dia(s.quando))}: {COMO[s.como]}</li>{/each}{#each faixas as f (f.nome)}{#each f.pontos as p (p.dia + p.v)}<li>{f.nome}, {diaCurto(p.dia)}: {p.diz}</li>{/each}{/each}</ul>
  {#if d.humor && !d.humor.length}<p class="miudo">Humor: peça para marcar no celular, em Entre sessões, e a linha aparece aqui.</p>{/if}
{/if}

<style>
  header {
    margin-bottom: 10px;
  }
  .periodo {
    gap: 6px;
  }
  .grafico {
    position: relative;
    touch-action: pan-y;
    border-radius: var(--r-m);
  }
  .nome {
    display: flex;
    flex-wrap: wrap;
    gap: 0 8px;
    margin-top: 8px;
    font-size: 13px;
  }
  .nome span,
  .datas {
    color: var(--tinta-3);
  }
  output {
    margin-left: auto;
    font-variant-numeric: tabular-nums;
  }
  svg {
    display: block;
    overflow: visible;
  }
  line {
    stroke: var(--linha-forte);
  }
  .topo {
    stroke: var(--linha);
  }
  path {
    fill: none;
    stroke: var(--tinta-2);
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  circle {
    fill: var(--papel);
    stroke: var(--tinta-2);
    stroke-width: 2;
    transition: r 180ms var(--curva);
  }
  circle.vez {
    fill: var(--cor);
    stroke: var(--tinta);
  }
  .veio {
    fill: var(--tinta-2);
  }
  .falta {
    stroke: var(--atencao);
  }
  .fio {
    position: absolute;
    top: 26px;
    bottom: 20px;
    width: 1px;
    background: var(--cor);
    pointer-events: none;
  }
  .datas {
    display: flex;
    justify-content: space-between;
    font-size: 12px;
  }
</style>
