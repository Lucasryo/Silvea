<script lang="ts">
  import { hora } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import { dia } from './dia.svelte';
  import { choque, EQUIPE, MANHA, vagas, type Horario } from './regra';

  /** A grade da agenda, com o mesmo gesto do sistema: puxar no mouse, ou tocar na pessoa e escolher a vaga. */
  const { onmudou }: { onmudou: () => void } = $props();
  const PX = 1.75;
  /** No dedo a vaga precisa de altura: mostra de meia em meia hora. */
  const dedo = matchMedia('(pointer: coarse)').matches;
  const y = (m: number): number => (m - MANHA.de) * PX;
  const horas = [8, 9, 10, 11, 12].map((h) => h * 60);
  let corpo: HTMLDivElement;
  let pondo = $state<string | null>(null);
  let leva = $state<{ c: Horario; dx: number; dy: number; w: number; x: number; y: number; prof: string; min: number; choca: Horario | null; fora: boolean } | null>(null);
  let engole = false;
  const posto = $derived(dia.horarios.find((x) => x.id === pondo));
  const mexeu = $derived(dia.feitos.some((f) => f.alvo.startsWith('h:')));

  function poe(c: Horario, prof: string, min: number): void {
    pondo = null;
    if (prof === c.prof && min === c.de) return;
    const [p0, m0] = [c.prof, c.de];
    const troca = (p: string, m: number) => (): void => {
      dia.horarios = dia.horarios.map((x) => (x.id === c.id ? { ...x, prof: p, de: m } : x));
      onmudou();
    };
    const quem = EQUIPE.find((q) => q.id === prof)!;
    dia.faz(`h:${c.id}`, `${primeiro(c.nome)} às ${hora(min)}${prof === p0 ? '' : `, com ${quem.nome}`}`, troca(prof, min), troca(p0, m0));
  }
  function pega(e: PointerEvent, c: Horario): void {
    if (e.button || e.pointerType === 'touch') return;
    const b = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const [x0, y0] = [e.clientX, e.clientY];
    const anda = (m: PointerEvent): void => {
      if (!leva && Math.hypot(m.clientX - x0, m.clientY - y0) < 6) return;
      m.preventDefault();
      pondo = null;
      const cols = [...corpo.querySelectorAll('.col')].map((n) => n.getBoundingClientRect());
      const i = cols.findIndex((r) => m.clientX >= r.left && m.clientX < r.right);
      const min = Math.max(MANHA.de, Math.min(MANHA.ate - c.dura, Math.round((MANHA.de + (m.clientY - (y0 - b.y) - corpo.getBoundingClientRect().top) / PX) / 15) * 15));
      const prof = EQUIPE[i]?.id ?? c.prof;
      leva = { c, dx: x0 - b.x, dy: y0 - b.y, w: b.width, x: m.clientX, y: m.clientY, prof, min, choca: choque(dia.horarios, c, prof, min), fora: i < 0 };
    };
    const fim = (ok: boolean): void => {
      removeEventListener('pointermove', anda);
      removeEventListener('pointerup', solta);
      removeEventListener('pointercancel', cancela);
      removeEventListener('keydown', esc, true);
      const l = leva;
      leva = null;
      if (!l) return;
      engole = true;
      setTimeout(() => (engole = false));
      if (ok && !l.fora && !l.choca) poe(c, l.prof, l.min);
    };
    const solta = (): void => fim(true);
    const cancela = (): void => fim(false);
    const esc = (k: KeyboardEvent): void => void (k.key === 'Escape' && fim(false));
    addEventListener('pointermove', anda);
    addEventListener('pointerup', solta);
    addEventListener('pointercancel', cancela);
    addEventListener('keydown', esc, true);
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (pondo = null)} />
<div class="grade">
  <div class="cab"><span></span>{#each EQUIPE as q (q.id)}<h3 class="corta" style:--p={q.cor}>{q.nome}</h3>{/each}</div>
  <div class="corpo" bind:this={corpo} style:height="{y(MANHA.ate)}px">
    <div class="horas" aria-hidden="true">{#each horas as h (h)}<span style:top="{y(h)}px">{hora(h)}</span>{/each}</div>
    {#each EQUIPE as q (q.id)}
      <div class={['col', { recebe: leva && !leva.fora && leva.prof === q.id }]} style:--p={q.cor} style:background-size="100% {60 * PX}px" role="group" aria-label={q.nome}>
        {#each dia.horarios.filter((c) => c.prof === q.id && c.de < MANHA.ate) as c (c.id)}
          <button
            class={['c', { levando: leva?.c.id === c.id, sim: pondo === c.id, apaga: pondo && pondo !== c.id, chama: c.id === 'nair' && !mexeu && !pondo && !leva }]}
            style:top="{y(c.de) + 1}px"
            style:height="{c.dura * PX - 2}px"
            aria-pressed={pondo === c.id}
            aria-label="{c.nome}, {hora(c.de)}, {c.tipo}. Mudar de horário"
            onpointerdown={(e) => pega(e, c)}
            onclick={() => engole || (pondo = pondo === c.id ? null : c.id)}
          ><b class="corta">{c.nome}</b><small class="corta">{hora(c.de)}<span>, {c.tipo.toLowerCase()}</span></small></button>
        {/each}
        {#if leva && !leva.fora && leva.prof === q.id}<div class={['sombra', { ruim: leva.choca }]} style:top="{y(leva.min)}px" style:height="{leva.c.dura * PX}px"><b>{hora(leva.min)}</b> {leva.choca ? `${primeiro(leva.choca.nome)} está aqui` : ''}</div>{/if}
        {#if posto}{#each vagas(dia.horarios, posto, q.id).filter((m) => !dedo || m % 30 === 0) as m, i (m)}<button class="vaga" style:--i={i} style:top="{y(m) + 1}px" aria-label="{q.nome}, {hora(m)}" onclick={() => poe(posto, q.id, m)}>{hora(m)}</button>{/each}{/if}
      </div>
    {/each}
  </div>
</div>
{#if leva}<div class="fantasma" style:width="{leva.w}px" style:transform="translate({leva.x - leva.dx}px, {leva.y - leva.dy}px) rotate(1.2deg)"><b>{leva.c.nome}</b><small>{hora(leva.min)}</small></div>{/if}

<style>
  .grade {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
    overflow: hidden;
    box-shadow: var(--sombra);
  }
  .cab,
  .corpo {
    display: grid;
    grid-template-columns: 60px repeat(3, minmax(0, 1fr));
  }
  .cab {
    border-bottom: 1px solid var(--linha-forte);
  }
  h3 {
    position: relative;
    padding: 11px 12px 11px 18px;
    border-left: 1px solid var(--linha);
  }
  h3::before {
    content: '';
    position: absolute;
    left: 7px;
    top: 11px;
    bottom: 11px;
    width: 3px;
    border-radius: 3px;
    background: var(--p);
  }
  .corpo {
    position: relative;
  }
  .horas {
    position: relative;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .horas span {
    position: absolute;
    right: 12px;
    margin-top: -10px;
  }
  .horas span:first-child {
    margin-top: 2px;
  }
  .horas span:last-child {
    margin-top: -20px;
  }
  .col {
    position: relative;
    border-left: 1px solid var(--linha);
    background-image: linear-gradient(var(--linha) 1px, transparent 1px);
  }
  .recebe {
    background-color: color-mix(in srgb, var(--suave) 40%, transparent);
  }
  .c {
    position: absolute;
    left: 4px;
    right: 4px;
    z-index: 1;
    padding: 5px 9px 5px 15px;
    border: 1px solid color-mix(in srgb, var(--p) 16%, #fff);
    border-radius: 8px;
    background: linear-gradient(90deg, color-mix(in srgb, var(--p) 11%, #fff), color-mix(in srgb, var(--p) 4%, #fff));
    overflow: hidden;
    line-height: 1.35;
    cursor: grab;
    user-select: none;
    -webkit-user-select: none;
    transition: top 420ms var(--curva), transform 180ms var(--curva), box-shadow 180ms, opacity 220ms, border-color 180ms;
  }
  .c::before {
    content: '';
    position: absolute;
    left: 5px;
    top: 6px;
    bottom: 6px;
    width: 3px;
    border-radius: 3px;
    background: var(--p);
  }
  .c:hover,
  .sim {
    border-color: color-mix(in srgb, var(--p) 45%, #fff);
    transform: translateY(-1px);
    box-shadow: var(--sombra);
  }
  .levando {
    opacity: 0.35;
  }
  .apaga {
    opacity: 0.4;
  }
  .c b {
    display: block;
    font-weight: 600;
  }
  .c small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  /* O convite: o cartão da Nair levanta, anda um pouco e volta. Para na primeira mudança. */
  .chama {
    border-color: color-mix(in srgb, var(--p) 45%, #fff);
    box-shadow: var(--sombra);
    animation: chama 3.4s 1.2s var(--curva) 3;
  }
  @keyframes chama {
    0%,
    46%,
    100% {
      transform: none;
    }
    14%,
    26% {
      transform: translate(5px, 14px) rotate(1.1deg);
      box-shadow: var(--sombra-alta);
    }
  }
  .sombra {
    position: absolute;
    left: 4px;
    right: 4px;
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
    left: 5px;
    right: 5px;
    z-index: 3;
    height: 24px;
    border: 1px dashed var(--cor);
    border-radius: var(--r-p);
    background: var(--suave);
    color: var(--link);
    font-size: 12.5px;
    font-weight: 600;
    text-align: center;
    animation: vaga 320ms calc(var(--i) * 22ms) var(--curva) backwards;
  }
  @media (pointer: coarse) {
    .vaga {
      height: 46px;
    }
  }
  .vaga:hover {
    background: var(--cor);
    color: #fff;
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
    z-index: 50;
    padding: 6px 10px 6px 15px;
    border-radius: var(--r);
    background: #fff;
    box-shadow: var(--sombra-alta);
    pointer-events: none;
    cursor: grabbing;
  }
  .fantasma small {
    display: block;
    color: var(--link);
    font-weight: 600;
  }
  @media (max-width: 760px) {
    .cab,
    .corpo {
      grid-template-columns: 38px repeat(3, minmax(0, 1fr));
    }
    .horas {
      font-size: 11px;
    }
    .horas span {
      right: 5px;
    }
    h3 {
      padding: 9px 6px 9px 12px;
      font-size: 12px;
    }
    h3::before {
      left: 5px;
    }
    .c {
      left: 2px;
      right: 2px;
      padding: 4px 3px 4px 10px;
      font-size: 12px;
    }
    .c::before {
      left: 3px;
    }
    .c small {
      font-size: 11.5px;
    }
    .c span {
      display: none;
    }
    .vaga {
      left: 2px;
      right: 2px;
    }
  }
</style>
