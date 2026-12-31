<script lang="ts">
  import type { Aberta, Horarios } from '../gestao/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, hora, SEMANA } from '../nucleo/tempo';
  import { fraseDaSemana, ORDEM } from './abre';

  /** A semana desenhada: puxe a ponta da faixa para mudar a hora. No teclado, as setas andam 15 minutos. */
  const { v, pode, junto, onmudou }: { v: Aberta[]; pode: boolean; /** Quem atende muda junto com a clínica: todos com esta pausa, ou cada um com a sua. */ junto?: { pausa: { de_min: number; ate_min: number } | null } | { cada_um: true }; onmudou: (h: Horarios) => void } = $props();
  const DE = 360, ATE = 1320, PASSO = 15;
  let puxa = $state.raw<Aberta[] | null>(null);
  let segura = $state.raw<{ dia: number; ponta: 'de_min' | 'ate_min'; el: HTMLElement } | null>(null);
  const agora = $derived(puxa ?? v);
  const x = (m: number): number => ((Math.max(DE, Math.min(ATE, m)) - DE) / (ATE - DE)) * 100;
  let ultimo = 0;

  async function guarda(novo: Aberta[], antes: Aberta[]): Promise<void> {
    puxa = novo;
    const meu = ++ultimo;
    try {
      const h = await pede<Horarios>('PUT', '/horarios', { dias: novo, ...(junto && { quem_atende: junto }) });
      onmudou(h?.dias ? h : { dias: novo, feriados: [] });
      if (meu === ultimo) avisos.mostra(fraseDaSemana(novo), () => void guarda(antes, novo));
    } catch (e) {
      avisos.ruim(recado(e));
    }
    if (meu === ultimo) puxa = null;
  }
  const com = (dia: number, m: Partial<Aberta>): Aberta[] => agora.map((a) => (a.dia === dia ? { ...a, ...m } : a));
  function limpa(a: Aberta, ponta: 'de_min' | 'ate_min', m: number): number {
    const n = Math.round(m / PASSO) * PASSO;
    return ponta === 'de_min' ? Math.max(0, Math.min(a.ate_min - 30, n)) : Math.min(1440, Math.max(a.de_min + 30, n));
  }
  function anda(e: PointerEvent): void {
    if (!segura) return;
    const r = segura.el.getBoundingClientRect();
    const a = agora.find((d) => d.dia === segura!.dia)!;
    puxa = com(a.dia, { [segura.ponta]: limpa(a, segura.ponta, DE + ((e.clientX - r.left) / r.width) * (ATE - DE)) });
  }
  function solta(): void {
    const novo = puxa;
    segura = null;
    if (novo && JSON.stringify(novo) !== JSON.stringify(v)) void guarda(novo, v);
    else puxa = null;
  }
  let t: ReturnType<typeof setTimeout> | undefined;
  function tecla(e: KeyboardEvent, a: Aberta, ponta: 'de_min' | 'ate_min'): void {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowUp' ? PASSO : e.key === 'ArrowLeft' || e.key === 'ArrowDown' ? -PASSO : 0;
    if (!d) return;
    e.preventDefault();
    puxa = com(a.dia, { [ponta]: limpa(a, ponta, a[ponta] + d) });
    clearTimeout(t);
    t = setTimeout(solta, 700);
  }
  const liga = (dia: number): void => void guarda(agora.some((a) => a.dia === dia) ? agora.filter((a) => a.dia !== dia) : [...agora, { dia, de_min: 480, ate_min: dia === 6 ? 720 : 1080 }], v);
  const copia = (a: Aberta): void => void guarda([...agora.filter((d) => d.dia === 0 || d.dia === 6), ...[1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: a.de_min, ate_min: a.ate_min }))], v);
  const diferem = $derived(new Set(agora.filter((a) => a.dia > 0 && a.dia < 6).map((a) => `${a.de_min} ${a.ate_min}`)).size > 1);
</script>

<svelte:window onpointermove={anda} onpointerup={() => segura && solta()} onpointercancel={() => { segura = null; puxa = null; }} />
<p class="frase">{fraseDaSemana(agora)}</p>
<div class="regua" aria-hidden="true">{#each [8, 12, 16, 20] as h (h)}<span style:left="{x(h * 60)}%">{h}h</span>{/each}</div>
<ul>
  {#each ORDEM as d, i (d)}
    {const a = $derived(agora.find((z) => z.dia === d))}
    <li class="sobe" style:--i={i}>
      <b>{alta(SEMANA[d]!)}</b>
      <div class="trilho">
        {#if a}
          <i class="agua" style:left="{x(a.de_min)}%" style:right="{100 - x(a.ate_min)}%"></i>
          {#if pode}{#each ['de_min', 'ate_min'] as const as ponta (ponta)}
            <span class={['ponta', { indo: segura?.dia === d && segura.ponta === ponta }]} style:left="{x(a[ponta])}%" role="slider" tabindex="0" aria-label="{alta(SEMANA[d]!)}, {ponta === 'de_min' ? 'abre' : 'fecha'}" aria-valuemin={0} aria-valuemax={1440} aria-valuenow={a[ponta]} aria-valuetext={hora(a[ponta])} onkeydown={(e) => tecla(e, a, ponta)}
              onpointerdown={(e) => { e.preventDefault(); e.currentTarget.focus(); segura = { dia: d, ponta, el: e.currentTarget.parentElement! }; }}>{#if segura?.dia === d && segura.ponta === ponta}<em>{hora(a[ponta])}</em>{/if}</span>
          {/each}{/if}
        {/if}
      </div>
      <span class="hora">{a ? `${hora(a.de_min)} às ${hora(a.ate_min)}` : 'Fechado'}</span>
      {#if pode}<button class="bt solto" aria-label="{a ? 'Fechar' : 'Abrir'} {SEMANA[d]}" onclick={() => liga(d)}>{a ? 'Fechar' : 'Abrir'}</button>{/if}
    </li>
  {/each}
</ul>
{#if pode && diferem}<button class="bt link igual" onclick={() => copia(agora.find((a) => a.dia === 1) ?? agora[0]!)}>Deixar de segunda a sexta igual à segunda</button>{/if}

<style>
  .frase {
    margin-bottom: 10px;
    color: var(--tinta-2);
  }
  .regua {
    position: relative;
    height: 22px;
    margin: 0 190px 0 80px;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .regua span {
    position: absolute;
    transform: translateX(-50%);
  }
  li {
    display: grid;
    grid-template-columns: 68px 1fr 104px 62px;
    align-items: center;
    gap: 12px;
    min-height: var(--alvo-g);
    border-top: 1px solid var(--linha);
  }
  b {
    font-weight: 600;
  }
  .trilho {
    position: relative;
    height: 14px;
    border-radius: var(--r-p);
    background: var(--nevoa);
    touch-action: none;
  }
  .agua {
    position: absolute;
    inset-block: 0;
    border-radius: var(--r-p);
    background: color-mix(in srgb, var(--cor) 28%, var(--papel));
  }
  .ponta {
    position: absolute;
    top: 50%;
    width: var(--alvo);
    height: var(--alvo);
    margin: calc(var(--alvo) / -2);
    border-radius: var(--r);
    cursor: ew-resize;
  }
  .ponta::before {
    content: '';
    position: absolute;
    inset: 7px calc(50% - 3px);
    border-radius: 3px;
    background: var(--cor);
    transition: inset 200ms var(--curva);
  }
  .ponta:hover::before,
  .ponta:focus-visible::before,
  .indo::before {
    inset: 4px calc(50% - 4px);
  }
  em {
    position: absolute;
    bottom: 100%;
    left: 50%;
    z-index: 2;
    padding: 4px 10px;
    border-radius: var(--r-p);
    background: var(--tinta);
    color: var(--papel);
    font-size: 13px;
    font-style: normal;
    font-weight: 600;
    transform: translateX(-50%);
  }
  .hora {
    color: var(--tinta-2);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  li .bt {
    padding: 0 8px;
    font-size: 13px;
  }
  .igual {
    margin-top: 6px;
  }
  @media (max-width: 760px) {
    .regua {
      display: none;
    }
    li {
      grid-template-columns: 1fr auto auto;
      gap: 0 10px;
      padding: 4px 0 14px;
    }
    .trilho {
      grid-area: 2 / 1 / 3 / 4;
      margin: 4px 10px;
    }
  }
</style>
