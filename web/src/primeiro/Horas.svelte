<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { ORDEM } from '../config/abre';
  import type { Aberta, Horarios } from '../gestao/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { alta, duracao, hora, SEMANA } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Trecho from '../pecas/Trecho.svelte';
  import { juntos, quais, separa, trocaDias, vagas, type Junto, type Parada } from './frase';

  /** Os horários numa frase: toca na palavra, troca, e a semana se monta atrás na mesma hora. */
  const { h, dura, pode, onmudou }: { h: Horarios; dura: number; pode: boolean; onmudou: (h: Horarios) => void } = $props();
  type Estado = { dias: Aberta[]; pausa: Parada | null };
  let novo = $state.raw<Estado | null>(null);
  const v = $derived<Estado>(novo ?? { dias: h.dias, pausa: h.pausa ?? null });
  const g = $derived(juntos(v.dias));
  type Parte = 'dias' | 'de_min' | 'ate_min' | 'pausa';
  let pop = $state.raw<{ q: Parte; n: number; de: Origem } | null>(null);
  const livres = $derived(ORDEM.filter((d) => !v.dias.some((a) => a.dia === d)));

  const de = $derived(Math.floor(Math.min(480, ...v.dias.map((a) => a.de_min)) / 60) * 60);
  const ate = $derived(Math.ceil(Math.max(1080, ...v.dias.map((a) => a.ate_min)) / 60) * 60);
  const y = (m: number): number => ((m - de) / (ate - de)) * 100;
  const horas = $derived(Array.from({ length: Math.floor((ate - de) / 120) + 1 }, (_, i) => de + i * 120));
  const colunas = $derived(ORDEM.map((d) => { const a = v.dias.find((x) => x.dia === d); return { d, v: a ? vagas(a, v.pausa, dura) : [] }; }));
  const total = $derived(colunas.reduce((s, c) => s + c.v.length, 0));

  let t: ReturnType<typeof setTimeout> | undefined;
  let antes: Estado | null = null;
  let vez = 0;
  /** A tela muda já. O servidor recebe quando a pessoa para de tocar. */
  function muda(n: Estado): void {
    antes ??= v;
    novo = n;
    clearTimeout(t);
    t = setTimeout(() => void guarda(n, antes!), 600);
  }
  async function guarda(n: Estado, volta: Estado): Promise<void> {
    antes = null;
    const minha = ++vez;
    try {
      await pede('PUT', '/horarios', { dias: n.dias, quem_atende: { pausa: n.pausa } });
      onmudou({ ...h, ...n });
      if (minha === vez) avisos.mostra('Horário guardado.', () => { novo = volta; void guarda(volta, n); }, 'desfazer o horário');
    } catch (e) {
      avisos.ruim(recado(e));
    }
    if (minha === vez && novo === n) novo = null;
  }
  const comGrupos = (x: Junto[]): void => muda({ ...v, dias: separa(x) });
  const abre = (q: Parte, n = 0) => (e: Event): void => void (pop = { q, n, de: origemDe(e) });
  function liga(d: number): void {
    const j = g[pop!.n]!;
    const dias = j.dias.includes(d) ? j.dias.filter((x) => x !== d) : [...j.dias, d];
    if (dias.length) comGrupos(trocaDias(g, pop!.n, dias));
    // Pode ter engolido o pedaço de antes: o pop continua no que a pessoa está mexendo.
    const n = juntos(novo!.dias).findIndex((x) => x.dias.includes(dias.find((x) => j.dias.includes(x)) ?? d));
    if (n >= 0 && pop) pop = { ...pop, n };
  }
  function troca(ponta: 'de_min' | 'ate_min', m: number): void {
    const n = pop!.n;
    comGrupos(g.map((j, i) => (i !== n ? j : ponta === 'de_min' ? { ...j, de_min: m, ate_min: Math.max(j.ate_min, Math.min(1440, m + 60)) } : { ...j, ate_min: m, de_min: Math.min(j.de_min, Math.max(0, m - 60)) })));
  }
  function outro(): void {
    const d = livres.includes(6) ? 6 : livres[0]!;
    muda({ ...v, dias: [...v.dias, { dia: d, de_min: 480, ate_min: 720 }].sort((a, b) => a.dia - b.dia) });
  }
  const PARADAS: (Parada | null)[] = [null, { de_min: 720, ate_min: 780 }, { de_min: 720, ate_min: 840 }, { de_min: 780, ate_min: 840 }];
  const igual = (a: Parada | null, b: Parada | null): boolean => a?.de_min === b?.de_min && a?.ate_min === b?.ate_min;
  const dizPausa = (p: Parada | null): string => (p ? `das ${hora(p.de_min)} às ${hora(p.ate_min)}` : 'Sem pausa');
  const leHora = (t: string): number | null => (/^\d\d:\d\d/.test(t) ? Number(t.slice(0, 2)) * 60 + Number(t.slice(3, 5)) : null);
  function pausaEscrita(ponta: keyof Parada, t: string): void {
    const m = leHora(t);
    if (m === null) return;
    const p = { ...(v.pausa ?? { de_min: 720, ate_min: 780 }), [ponta]: m };
    if (p.ate_min > p.de_min) muda({ ...v, pausa: p });
  }
  const opcoes = $derived(Array.from({ length: 33 }, (_, i) => 360 + i * 30));
</script>

<div class="horas">
  <div class="semana" aria-hidden="true">
    {#each horas as m (m)}<span class="marca" style:top="calc(24px + (100% - 24px) * {y(m) / 100})">{hora(m)}</span>{/each}
    {#each colunas as c (c.d)}
      <div class={['dia', { fechado: !c.v.length }]}><b>{SEMANA[c.d]!.slice(0, 3)}</b>
        <div class="col">{#each c.v as m, i (`${m} ${dura}`)}<i style:--i={i} style:top="{y(m)}%" style:height="calc({(dura / (ate - de)) * 100}% - 2px)"></i>{/each}</div>
      </div>
    {/each}
  </div>
  <div class="diz">
    {#if g.length}
      <p class="frase">{pal.sozinho ? 'Atendo' : 'A clínica atende'} {#each g as j, i (i)}{i ? (i === g.length - 1 ? ' e ' : ', ') : ''}{#if pode}<Trecho nome="Dias: {quais(j.dias)}. Trocar" onabre={abre('dias', i)}>{quais(j.dias)}</Trecho>, das <Trecho nome="Começa às {hora(j.de_min)}. Trocar" onabre={abre('de_min', i)}>{hora(j.de_min)}</Trecho> às <Trecho nome="Termina às {hora(j.ate_min)}. Trocar" onabre={abre('ate_min', i)}>{hora(j.ate_min)}</Trecho>{:else}{quais(j.dias)}, das {hora(j.de_min)} às {hora(j.ate_min)}{/if}{/each}, {#if pode}<Trecho nome="Pausa: {dizPausa(v.pausa)}. Trocar" fraco={!v.pausa} onabre={abre('pausa')}>{v.pausa ? `com pausa ${dizPausa(v.pausa)}` : 'sem pausa'}</Trecho>{:else}{v.pausa ? `com pausa ${dizPausa(v.pausa)}` : 'sem pausa'}{/if}.</p>
      <p class="conta" aria-live="polite">{total ? `Cabem ${plural(total, 'atendimento', 'atendimentos')} de ${duracao(dura)} na semana${pal.sozinho ? '' : ', para cada pessoa'}.` : 'Neste tempo não cabe nenhum atendimento.'}</p>
      {#if pode && livres.length}<button class="bt solto mais" onclick={outro}>Outro horário para outro dia</button>{/if}
      {#if h.proprios}<p class="miudo">{h.proprios === 1 ? 'Uma pessoa tem' : `${h.proprios} pessoas têm`} o próprio horário e não mudam por aqui.</p>{/if}
    {:else}
      <p class="frase">A clínica ainda não tem horário.</p>
      {#if pode}<button class="bt tinta" onclick={() => muda({ ...v, dias: [1, 2, 3, 4, 5].map((dia) => ({ dia, de_min: 480, ate_min: 1080 })) })}>Atender de segunda a sexta</button>{/if}
    {/if}
  </div>
</div>

{#if pop?.q === 'dias' && g[pop.n]}
  <Pop capa="agenda" titulo="Em quais dias?" de={pop.de} largura={330} onfecha={() => (pop = null)}>
    <div class="dias">{#each ORDEM as d (d)}<button class="pilula" data-foco={d === g[pop.n]!.dias[0] ? true : undefined} aria-pressed={g[pop.n]!.dias.includes(d)} onclick={() => liga(d)}>{alta(SEMANA[d]!)}</button>{/each}</div>
    {#if g.length > 1}<button class="bt solto tira" onclick={() => { const n = pop!.n; pop = null; comGrupos(g.filter((_, i) => i !== n)); }}>Tirar este horário</button>{/if}
  </Pop>
{:else if (pop?.q === 'de_min' || pop?.q === 'ate_min') && g[pop.n]}
  {const q = $derived(pop.q as 'de_min' | 'ate_min')}
  {const agora = $derived(g[pop.n]![q])}
  <Pop titulo={q === 'de_min' ? 'Começa a que horas?' : 'Termina a que horas?'} de={pop.de} largura={330} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      <div class="relogio">{#each opcoes as m (m)}<button class="pilula" data-foco={m === agora ? true : undefined} aria-pressed={m === agora} onclick={() => { troca(q, m); fecha(); }}>{hora(m)}</button>{/each}</div>
      <label class="campo outra"><span>Outra hora</span><input class="entrada" type="time" step="300" value={hora(Math.min(agora, 1439))} onchange={(e) => { const m = leHora(e.currentTarget.value); if (m !== null) troca(q, m); }} /></label>
    {/snippet}
  </Pop>
{:else if pop?.q === 'pausa'}
  <Pop titulo="Tem pausa no meio?" sub={pal.sozinho ? 'Ninguém marca nesse tempo.' : 'Vale para quem atende no horário da clínica.'} de={pop.de} largura={330} onfecha={() => (pop = null)}>
    <div class="dias">{#each PARADAS as p, i (i)}<button class="pilula" data-foco={igual(p, v.pausa) ? true : undefined} aria-pressed={igual(p, v.pausa)} onclick={() => muda({ ...v, pausa: p })}>{alta(dizPausa(p))}</button>{/each}</div>
    <div class="par"><label class="campo"><span>Das</span><input class="entrada" type="time" step="300" value={v.pausa ? hora(v.pausa.de_min) : ''} onchange={(e) => pausaEscrita('de_min', e.currentTarget.value)} /></label><label class="campo"><span>Às</span><input class="entrada" type="time" step="300" value={v.pausa ? hora(v.pausa.ate_min) : ''} onchange={(e) => pausaEscrita('ate_min', e.currentTarget.value)} /></label></div>
  </Pop>
{/if}

<style>
  .horas {
    display: grid;
    overflow: hidden;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
  }
  .semana {
    position: relative;
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 5px;
    height: 238px;
    padding: 12px 14px 0 50px;
    background: var(--nevoa);
  }
  .marca {
    position: absolute;
    left: 14px;
    margin-top: 5px;
    color: var(--tinta-3);
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }
  .marca:last-of-type {
    display: none;
  }
  .dia {
    display: grid;
    grid-template-rows: 24px 1fr;
    min-width: 0;
  }
  .dia b {
    font-size: 12px;
    font-weight: 600;
    text-align: center;
    transition: color 280ms;
  }
  .fechado b {
    color: var(--tinta-3);
    font-weight: 400;
  }
  .col {
    position: relative;
  }
  .col i {
    position: absolute;
    inset-inline: 0;
    border-radius: 4px;
    background: color-mix(in srgb, var(--cor) 34%, var(--papel));
    transform-origin: 50% 0;
    transition: top 320ms var(--curva), height 320ms var(--curva);
    animation: nasce 380ms var(--curva) calc(var(--i) * 16ms) backwards;
  }
  @keyframes nasce {
    from {
      opacity: 0;
      scale: 0.7 0.2;
      background: var(--cor);
    }
  }
  .diz {
    z-index: 1;
    display: grid;
    justify-items: start;
    gap: 8px;
    padding: 18px 18px 14px;
    border-top: 1px solid var(--linha);
  }
  .frase {
    font-size: 19px;
    font-weight: 500;
    letter-spacing: -0.015em;
    line-height: 1.75;
  }
  .conta {
    color: var(--tinta-2);
  }
  .mais {
    margin-left: -13px;
  }
  .dias {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .relogio {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 6px;
    max-height: 232px;
    overflow: auto;
    padding: 3px;
    margin: -3px;
  }
  .relogio .pilula {
    justify-content: center;
    padding: 0;
    font-variant-numeric: tabular-nums;
  }
  .outra,
  .par {
    margin-top: 14px;
  }
  .par {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .tira {
    margin: 10px 0 0 -13px;
  }
  @media (max-width: 560px) {
    .semana {
      height: 188px;
      gap: 3px;
      padding: 10px 10px 0 44px;
    }
    .marca {
      left: 9px;
    }
    .diz {
      padding: 14px 14px 10px;
    }
    .frase {
      font-size: 17px;
    }
  }
</style>
