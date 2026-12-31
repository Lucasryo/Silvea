<script lang="ts">
  import { avisos } from '../nucleo/avisos.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { hora, instante } from '../nucleo/tempo';
  import type { Bloqueio, Compromisso } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Cartao from './Cartao.svelte';
  import type { Lugar } from './estado.svelte';
  import { arredonda, cruza, movel, ondeCabe, raias } from './grade';
  import { pasta } from './pasta';
  import { opcoes, visao, type Coluna } from './visao.svelte';

  interface Props {
    /** Quando há alguém para pôr, as vagas viram botões. */
    pondo: { nome: string; dur: number; id: string | null; prof?: string | null } | null;
    /** Onde vai cair o agendamento que está sendo preenchido. */
    sombra: { chave: string; de: number; ate: number } | null;
    podeMover: boolean;
    podeMarcar: boolean;
    onabre: (c: Compromisso, de: Origem) => void;
    onvazio: (c: Coluna, min: number, de: Origem) => void;
    onbloqueio: (b: Bloqueio, de: Origem) => void;
    onpoe: (c: Coluna, min: number, de: Origem) => void;
    onmove: (c: Compromisso, l: Lugar, choca: Compromisso | null, de: Origem) => void;
  }
  const { pondo, sombra, podeMover, podeMarcar, onabre, onvazio, onbloqueio, onpoe, onmove }: Props = $props();

  /** O dia inteiro cabe na janela quando ela é alta; quando não é, a grade rola. */
  let alto = $state(innerHeight);
  const PX = $derived(visao.estreita ? 1.15 : Math.max(1.15, Math.min(1.7, (alto - 172) / (visao.regua.ate - visao.regua.de))));
  const r = $derived(visao.regua);
  const y = (m: number): number => (m - r.de) * PX;
  const horas = $derived(Array.from({ length: (r.ate - r.de) / 60 + 1 }, (_, i) => r.de + i * 60));
  const cols = $derived(visao.estreita ? visao.colunas.slice(visao.coluna, visao.coluna + 1) : visao.colunas);
  const temHoje = $derived(cols.some((c) => c.dia === sessao.hoje) && sessao.minuto >= r.de && sessao.minuto <= r.ate);
  const largo = $derived(cols.length <= 4);
  let corpo: HTMLDivElement;

  // Arrastar: o fantasma anda por transform, a grade não se mexe até soltar.
  let leva = $state<{ c: Compromisso; dur: number; dx: number; dy: number; w: number; h: number; x: number; y: number; alvo: { col: Coluna; min: number; choca: Compromisso | null; fechado: boolean } | null } | null>(null);
  let engole = false;

  function pega(e: PointerEvent, c: Compromisso, dur: number): void {
    if (!podeMover || !movel(c.situacao) || e.button || e.pointerType === 'touch' || pondo) return;
    const no = e.currentTarget as HTMLElement;
    const b = no.getBoundingClientRect();
    const x0 = e.clientX;
    const y0 = e.clientY;
    const anda = (m: PointerEvent): void => {
      if (!leva && Math.hypot(m.clientX - x0, m.clientY - y0) < 6) return;
      m.preventDefault();
      leva = { c, dur, dx: x0 - b.x, dy: y0 - b.y, w: b.width, h: b.height, x: m.clientX, y: m.clientY, alvo: acha(m.clientX, m.clientY - (y0 - b.y), c, dur) };
      if (m.clientY > innerHeight - 60) scrollBy(0, 14);
      else if (m.clientY < 60) scrollBy(0, -14);
    };
    const fim = (ok: boolean): void => {
      removeEventListener('pointermove', anda);
      removeEventListener('pointerup', solta);
      removeEventListener('pointercancel', cancela);
      removeEventListener('keydown', esc, true);
      const l = leva;
      leva = null;
      if (!l) return;
      // O navegador ainda manda um clique depois de soltar: esse não abre o cartão.
      engole = true;
      setTimeout(() => (engole = false));
      if (!ok || !l.alvo) return;
      const { col, min, choca, fechado } = l.alvo;
      if (fechado) return avisos.ruim('Este horário está fechado.');
      onmove(c, lugar(col, min, c), choca, { x: l.x, y: l.y, w: 1, h: 1 });
    };
    const solta = (): void => fim(true);
    const cancela = (): void => fim(false);
    const esc = (k: KeyboardEvent): void => {
      if (k.key !== 'Escape') return;
      k.stopPropagation();
      fim(false);
    };
    addEventListener('pointermove', anda);
    addEventListener('pointerup', solta);
    addEventListener('pointercancel', cancela);
    addEventListener('keydown', esc, true);
  }
  function lugar(col: Coluna, min: number, c: Compromisso): Lugar {
    return {
      inicio: instante(col.dia, min, sessao.fuso),
      profissional_id: col.profissional_id ?? c.profissional_id,
      sala_id: col.profissional_id === null ? col.sala_id : col.profissional_id === c.profissional_id ? c.sala_id : col.sala_id,
    };
  }
  function acha(x: number, topo: number, c: Compromisso, dur: number): NonNullable<typeof leva>['alvo'] {
    const i = [...corpo.querySelectorAll('.col')].findIndex((n) => {
      const b = n.getBoundingClientRect();
      return x >= b.left && x < b.right;
    });
    const col = cols[i];
    if (!col) return null;
    const min = Math.max(r.de, Math.min(r.ate - dur, arredonda(r.de + (topo - corpo.getBoundingClientRect().top) / PX)));
    const f = { de: min, ate: min + dur };
    return {
      col, min,
      choca: c.encaixe ? null : (col.cartoes.find((k) => k.c.id !== c.id && !k.c.encaixe && k.c.situacao !== 'faltou' && cruza(f, k))?.c ?? null),
      fechado: col.fechados.some((k) => k.bloqueio && cruza(f, k)),
    };
  }
  /** Os botões de hora de uma coluna. O que ficaria um por cima do outro vai lado a lado. */
  function vagas(c: Coluna, dur: number): { m: number; alt: number; raia: number; de: number }[] {
    const alt = Math.max(visao.estreita ? 32 : 24, Math.min(dur, 30) * PX - 3);
    const l = opcoes(c, dur, c.dia < sessao.hoje ? 1440 : c.dia === sessao.hoje ? sessao.minuto : 0);
    const r = raias(l.map((m) => ({ id: String(m), de: m, ate: m + (alt + 2) / PX })));
    return l.map((m) => ({ m, alt, ...r.get(String(m))! }));
  }
  function vazio(e: MouseEvent, col: Coluna): void {
    if (engole || !podeMarcar || pondo || e.target !== e.currentTarget) return;
    const min = Math.floor((r.de + (e.clientY - corpo.getBoundingClientRect().top) / PX) / 15) * 15;
    onvazio(col, min, { x: e.clientX, y: e.clientY, w: 1, h: 1 });
  }
</script>

<svelte:window onresize={() => (alto = innerHeight)} />
<div class="grade" style:--n={cols.length}>
  <div class="cab">
    <span></span>
    {#each cols as c (c.chave)}
      <div class={{ hoje: visao.modo === 'semana' && c.dia === sessao.hoje }} style:--p={c.profissional_id ? pasta(c.profissional_id) : 'var(--tinta-3)'}><h2 class="corta">{c.nome}</h2><p class="corta">{c.sub}&nbsp;</p></div>
    {/each}
  </div>
  <div class="corpo" bind:this={corpo} style:height="{y(r.ate)}px">
    <div class="horas" aria-hidden="true">
      {#each horas as h (h)}<span style:top="{y(h)}px" class={{ some: temHoje && Math.abs(h - sessao.minuto) < 16 }}>{hora(h)}</span>{/each}
      {#if temHoje}<b style:transform="translateY({y(sessao.minuto)}px)">{hora(sessao.minuto)}</b>{/if}
    </div>
    {#each cols as c, i (c.chave)}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class={['col', { clica: podeMarcar && !pondo, recebe: leva?.alvo?.col.chave === c.chave }]} style:--i={i} style:background-size="100% {60 * PX}px" onclick={(e) => vazio(e, c)}>
        <!-- Dia inteiro fechado, como feriado, começa antes da grade: só o pedaço que cabe nela aparece. -->
        <!-- O nome e o botão ficam onde ninguém cobre: quem usa o teclado vê onde está. -->
        {#each c.fechados.filter((f) => f.ate > r.de && f.de < r.ate) as f (`${f.de}${f.nome}`)}
          {const cabe = $derived(ondeCabe({ de: Math.max(f.de, r.de), ate: Math.min(f.ate, r.ate) }, f.bloqueio ? c.cartoes : [...c.cartoes, ...c.fechados.filter((k) => k.bloqueio)], (f.bloqueio ? 50 : 26) / PX))}
          <div class="fechado" style:top="{y(Math.max(f.de, r.de))}px" style:height="{(Math.min(f.ate, r.ate) - Math.max(f.de, r.de)) * PX}px"></div>
          {#if f.bloqueio && cabe}
            {const b = $derived(f.bloqueio)}
            <button class="fechado motivo" style:top="{y(cabe.de)}px" style:height="{(cabe.ate - cabe.de) * PX}px" onclick={(e) => onbloqueio(b, origemDe(e))}><b>{f.nome}</b><small>{f.sub}</small></button>
          {:else if cabe}<div class="fechado nome" style:top="{y(cabe.de)}px">{f.nome}</div>{/if}
        {/each}
        {#if c.dia === sessao.hoje && temHoje}<i class="agora" style:transform="translateY({y(sessao.minuto)}px)"></i>{/if}
        {#each c.cartoes as k (k.c.id)}
          <div class={['lugar', { apaga: pondo && pondo.id !== k.c.id }]} style:top="{y(k.de) + 1}px" style:height="{(k.ate - k.de) * PX - 2}px" style:left="calc({(k.raia / k.raiasTotal) * 100}% + 3px)" style:width="calc({100 / k.raiasTotal}% - 6px)">
            <Cartao
              c={k.c}
              alt={(k.ate - k.de) * PX}
              largo={largo && k.raiasTotal === 1}
              parte={c.dia === sessao.hoje ? Math.max(0, Math.min(1, (sessao.minuto - k.de) / (k.ate - k.de))) : 1}
              movel={podeMover && movel(k.c.situacao)}
              levando={leva?.c.id === k.c.id}
              onabre={(e) => !engole && onabre(k.c, origemDe(e))}
              onpega={(e) => pega(e, k.c, k.ate - k.de)}
            />
          </div>
        {/each}
        {#if sombra?.chave === c.chave}<div class="sombra" style:top="{y(sombra.de)}px" style:height="{(sombra.ate - sombra.de) * PX}px"><b>Novo</b> até {hora(sombra.ate)}</div>{/if}
        {#if leva?.alvo?.col.chave === c.chave}
          {const a = $derived(leva.alvo)}
          <div class={['sombra', { ruim: a.choca || a.fechado }]} style:top="{y(a.min)}px" style:height="{leva.dur * PX}px"><b>{hora(a.min)}</b> {a.fechado ? 'fechado' : a.choca ? `${a.choca.paciente.nome} está aqui` : ''}</div>
        {/if}
        {#if pondo && (!pondo.prof || !c.profissional_id || pondo.prof === c.profissional_id)}
          {#each vagas(c, pondo.dur) as { m, alt, raia, de }, n (m)}
            <button class="vaga" style:--i={n} style:top="{y(m) + 1}px" style:height="{alt}px" style:left="calc({(raia / de) * 100}% + 5px)" style:width="calc({100 / de}% - 10px)" aria-label="{c.nome}, {hora(m)}" onclick={(e) => onpoe(c, m, origemDe(e))}>{hora(m)}</button>
          {/each}
        {/if}
      </div>
    {/each}
  </div>
</div>
{#if leva}
  <div class="fantasma" style:width="{leva.w}px" style:height="{leva.h}px" style:transform="translate({leva.x - leva.dx}px, {leva.y - leva.dy}px) rotate(1.2deg)"><b>{leva.c.paciente.nome}</b>{#if leva.alvo}<small>{hora(leva.alvo.min)}</small>{/if}</div>
{/if}

<style>
  .grade {
    --eixo: 60px;
  }
  .cab,
  .corpo {
    display: grid;
    grid-template-columns: var(--eixo) repeat(var(--n), minmax(0, 1fr));
  }
  .cab {
    position: sticky;
    top: 60px;
    z-index: 4;
    border-bottom: 1px solid var(--linha-forte);
    background: var(--papel);
  }
  .cab > div {
    position: relative;
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    padding: 11px 12px 11px 16px;
    border-left: 1px solid var(--linha);
  }
  .cab > div::before {
    content: '';
    position: absolute;
    left: 6px;
    top: 12px;
    bottom: 12px;
    width: 3px;
    border-radius: 3px;
    background: var(--p);
  }
  /* Falta espaço: quem encolhe é o recado, não o dia. */
  .cab p {
    margin-left: auto;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .cab h2 {
    flex: none;
    max-width: 100%;
    font-size: 14px;
    letter-spacing: normal;
  }
  .cab .hoje h2 {
    color: var(--link);
  }
  .corpo {
    position: relative;
  }
  .horas {
    position: relative;
    font-size: 13px;
    color: var(--tinta-2);
    font-variant-numeric: tabular-nums;
  }
  .horas span {
    position: absolute;
    right: 12px;
    margin-top: -10px;
  }
  .horas span:first-child {
    margin-top: 0;
  }
  .some {
    opacity: 0;
  }
  .horas b {
    position: absolute;
    left: 0;
    right: 0;
    left: 8px;
    top: -9px;
    height: 18px;
    border-radius: 5px 0 0 5px;
    background: var(--ambar);
    color: var(--sobre-cor);
    font-size: 12.5px;
    font-weight: 600;
    line-height: 18px;
    text-align: center;
    z-index: 3;
    transition: transform 600ms var(--curva);
  }
  .col {
    position: relative;
    border-left: 1px solid var(--linha);
    background-image: linear-gradient(var(--linha) 1px, transparent 1px);
    animation: surge 320ms calc(var(--i) * 50ms) backwards;
  }
  .clica {
    cursor: cell;
  }
  .recebe {
    background-color: color-mix(in srgb, var(--suave) 40%, transparent);
  }
  .agora {
    position: absolute;
    left: 0;
    right: 0;
    top: -1px;
    height: 2px;
    background: var(--ambar);
    z-index: 0;
    pointer-events: none;
    transition: transform 600ms var(--curva);
  }
  .fechado {
    position: absolute;
    left: 0;
    right: 0;
    padding: 6px 14px;
    background: repeating-linear-gradient(135deg, var(--nevoa) 0 7px, var(--trama, #ecedec) 7px 8px);
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
    overflow: hidden;
    cursor: default;
  }
  .nome {
    background: none;
  }
  .motivo {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: flex-start;
    cursor: pointer;
    border-radius: var(--r);
    border: 1px solid var(--linha-forte);
  }
  .motivo small {
    font-size: 12px;
    font-weight: 400;
  }
  .lugar {
    position: absolute;
    z-index: 1;
    min-height: 20px;
    transition: opacity 220ms;
  }
  .apaga {
    opacity: 0.4;
  }
  .sombra {
    position: absolute;
    left: 3px;
    right: 3px;
    z-index: 2;
    padding: 4px 10px;
    border: 1px dashed var(--cor);
    border-radius: var(--r);
    background: color-mix(in srgb, var(--suave) 88%, transparent);
    color: var(--link);
    font-size: 12.5px;
    pointer-events: none;
    overflow: hidden;
  }
  .sombra.ruim {
    border-color: var(--critico);
    background: color-mix(in srgb, var(--critico-suave) 90%, transparent);
    color: var(--critico);
  }
  .vaga {
    position: absolute;
    z-index: 3;
    border: 1px dashed var(--cor);
    border-radius: var(--r);
    background: var(--suave);
    color: var(--link);
    font-size: 13px;
    font-weight: 600;
    text-align: center;
    animation: vaga 320ms calc(var(--i) * 22ms) var(--curva) backwards;
  }
  .vaga:hover {
    background: var(--cor);
    color: var(--sobre-cor);
  }
  @keyframes vaga {
    from {
      opacity: 0;
      transform: scale(0.9);
    }
  }
  .fantasma {
    position: fixed;
    left: 0;
    top: 0;
    z-index: 30;
    padding: 6px 10px;
    border-radius: var(--r);
    background: var(--papel);
    box-shadow: var(--sombra-alta);
    pointer-events: none;
    font-size: 13px;
    cursor: grabbing;
  }
  .fantasma small {
    display: block;
    color: var(--link);
    font-weight: 600;
  }
  @media (max-width: 760px) {
    .cab {
      display: none;
    }
  }
</style>
