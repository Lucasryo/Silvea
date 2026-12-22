<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { FaceDente } from '../nucleo/tipos';
  import { parado } from '../corpo/placa';
  import Icone from '../pecas/Icone.svelte';
  import type { NomeIcone } from '../pecas/icones';
  import Segmento from '../pecas/Segmento.svelte';
  import { CenaBoca, type Alvo, type Vista } from './cena';
  import { TODOS, type Boca } from './dados';

  export interface Rotulo { n: number; texto: string; icone: NomeIcone; tom: 'critico' | 'atencao' | 'neutro' | 'feito'; falta?: boolean }
  interface Props {
    boca: Boca;
    aberto: number | null;
    dentro: boolean;
    raizes: boolean;
    brilha: Set<number>;
    rotulos: Rotulo[];
    /** Para o paciente: sem número de dente e sem comandos. */
    simples: boolean;
    vista: Vista;
    onvista: (v: Vista) => void;
    onraizes: () => void;
    onabre: (n: number, e?: Event) => void;
    onface: (n: number, f: FaceDente) => void;
    onfecha: () => void;
    children?: Snippet | undefined;
  }
  const { boca, aberto, dentro, raizes, brilha, rotulos, simples, vista, onvista, onraizes, onabre, onface, onfecha, children }: Props = $props();

  let casa: HTMLDivElement;
  let cena = $state.raw<CenaBoca | null>(null);
  let pronto = $state(false);
  let sem3d = $state(false);
  let dica = $state<{ n: number; x: number; y: number } | null>(null);
  let margem = $state<HTMLDivElement>();
  let fios = $state<SVGSVGElement>();
  let numeros = $state<HTMLDivElement>();
  let caixa = $state<HTMLDivElement>();
  let fio = $state<SVGPathElement>();

  const cor = $derived.by((): [number, number, number] => {
    const c = sessao.clinica?.cor ?? '#0F6478';
    return [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16) / 255) as [number, number, number];
  });
  const alvo = $derived<Alvo>({ boca, aberto, dentro, raizes, brilha, cor });
  onMount(() => {
    const c = new CenaBoca(alvo, {
      toque: ({ n, f }) => {
        if (aberto === n && f) onface(n, f);
        else onabre(n);
      },
      sobre: (h, x, y) => (dica = h && h.n !== aberto && !simples ? { n: h.n, x, y } : null),
      quadro,
      esc: onfecha,
    });
    if (!c.serve) {
      sem3d = true;
      return;
    }
    c.poeEm(casa);
    c.pose(vista);
    c.liga().then(
      () => (pronto = true),
      () => (sem3d = true),
    );
    cena = c;
    return () => c.solta();
  });
  $effect(() => cena?.mostra(alvo));
  $effect(() => cena?.pose(vista));
  // Na tela estreita o dente pode ter sido tocado lá embaixo, na fileira: a boca volta para a vista.
  $effect(() => {
    if (aberto && innerWidth <= 900) casa.scrollIntoView({ block: 'start', behavior: parado() ? 'auto' : 'smooth' });
  });
  $effect(() => {
    void rotulos;
    cena?.acorda(600);
  });
  export const espiaDente = (n: number | null): void => cena?.espiaDente(n);
  export const espiaFace = (f: FaceDente | null): void => cena?.espiaFace(f);
  export const deLado = (l: number): void => cena?.deLado(l);

  /** As etiquetas moram na margem, ligadas ao dente por um fio. Move direto no elemento: são 60 vezes por segundo. */
  function quadro(s: { w: number; h: number }): void {
    if (!cena) return;
    const mostra = !aberto && pronto;
    if (margem && fios) {
      const curto = s.w < 620;
      const l = rotulos.flatMap((r, i) => {
        const p = cena!.naTela(r.n, r.falta ? 'falta' : 'meio', s);
        const b = margem!.children[i] as HTMLElement | undefined;
        return p && b ? [{ ...p, b, f: fios!.children[i] as SVGPathElement, esq: p.x < s.w / 2 }] : [];
      });
      for (const esq of [true, false]) {
        let y0 = 64;
        const g = l.filter((q) => q.esq === esq).sort((a, b) => a.y - b.y);
        g.forEach((q, i) => {
          const h = q.b.offsetHeight;
          const w = q.b.offsetWidth;
          const borda = curto ? 0 : Math.max(0, s.w / 2 - 430);
          const y = Math.max(y0, Math.min(q.y - h / 2, s.h - 56 - (g.length - i) * (h + 8)));
          const x = esq ? borda : s.w - w - borda;
          y0 = y + h + 8;
          q.b.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px)`;
          const bx = esq ? x + w : x;
          const by = y + h / 2;
          const m = (bx + q.x) / 2;
          q.f?.setAttribute('d', `M${bx.toFixed(1)} ${by.toFixed(1)}C${m.toFixed(1)} ${by.toFixed(1)} ${m.toFixed(1)} ${q.y.toFixed(1)} ${q.x.toFixed(1)} ${q.y.toFixed(1)}`);
        });
      }
    }
    if (numeros) {
      const o = mostra ? cena.mapa : 0;
      numeros.style.opacity = String(o);
      if (o > 0.01)
        TODOS.forEach((n, i) => {
          const p = cena!.naTela(n, 'numero', s);
          const e = numeros!.children[i] as HTMLElement;
          e.style.opacity = rotulos.some((r) => r.n === n) ? '0' : '1';
          if (p) e.style.transform = `translate(${p.x.toFixed(1)}px,${p.y.toFixed(1)}px) translate(-50%,-50%)`;
        });
    }
    if (!aberto) fio?.setAttribute('d', '');
    else if (caixa) {
      const p = cena.naTela(aberto, 'fora', s);
      const larga = innerWidth > 900;
      if (!p || !larga) {
        caixa.style.transform = '';
        fio?.setAttribute('d', '');
        return;
      }
      const w = caixa.offsetWidth;
      const h = caixa.offsetHeight;
      const x = s.w - w - 4;
      const y = Math.max(4, Math.min(s.h - h - 4, p.y - h * 0.45));
      caixa.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px)`;
      caixa.style.setProperty('--oy', `${Math.max(20, Math.min(h - 20, p.y - y)).toFixed(0)}px`);
      const fy = Math.min(y + h - 28, Math.max(y + 28, p.y));
      const m = (p.x + x) / 2;
      fio?.setAttribute('d', `M${p.x.toFixed(1)} ${p.y.toFixed(1)}C${m.toFixed(1)} ${p.y.toFixed(1)} ${m.toFixed(1)} ${fy.toFixed(1)} ${x.toFixed(1)} ${fy.toFixed(1)}`);
    }
  }
</script>

<div class={['palco', { sem3d, simples }]}>
  <div class="casa" bind:this={casa}>
    {#if sem3d}
      <p class="aviso surge">Este aparelho não abriu a boca em 3D. A fileira de dentes abaixo faz tudo o que ela faz.</p>
    {:else if !pronto}
      <p class="aviso surge" role="status">Montando os dentes</p>
    {/if}
    {#if !sem3d}
      <svg class={['fios', { some: aberto || !pronto }]} bind:this={fios} aria-hidden="true">{#each rotulos as r (r.n)}<path class={r.tom} />{/each}</svg>
      <div class={['margem', { some: aberto || !pronto }]} bind:this={margem} inert={Boolean(aberto) || !pronto}>
        {#each rotulos as r, i (r.n)}
          <button class={['rot', r.tom]} style:--i={i} aria-label="Dente {r.n}, {r.texto}. Abrir" onclick={(e) => onabre(r.n, e)} disabled={simples}
            ><span><i><Icone nome={r.icone} t={18} /></i>{#if !simples}<b>{r.n}</b>{/if}<small>{r.texto}</small></span></button
          >
        {/each}
      </div>
      <div class="numeros" bind:this={numeros} aria-hidden="true">{#each TODOS as n (n)}<span>{n}</span>{/each}</div>
      <svg class="fios" aria-hidden="true"><path class="fio" bind:this={fio} /></svg>
      {#if dica}<span class="dica" style:left="{dica.x}px" style:top="{dica.y}px">{dica.n}</span>{/if}
      <div class={['vistas', { some: aberto }]} inert={Boolean(aberto)}>
        <Segmento nome="Como ver a boca" opcoes={[{ v: 'fechada', t: 'Fechada' }, { v: 'aberta', t: 'Aberta' }, { v: 'mapa', t: 'Mapa' }]} valor={vista} onmuda={(v) => (v === vista ? cena?.pose(v) : onvista(v))} />
      </div>
      <div class="lentes">
        {#if !aberto && !simples}<button class={['bt', { ligado: raizes }]} aria-pressed={raizes} onclick={onraizes}>Ver raízes</button>{/if}
        <button class="bt so" aria-label="Afastar" onclick={() => cena?.zoom(1.25)}><Icone nome="menos" /></button><button class="bt so" aria-label="Aproximar" onclick={() => cena?.zoom(1 / 1.25)}><Icone nome="mais" /></button>
      </div>
    {/if}
  </div>
  {#if aberto && children}{#key aberto}<div class="caixa" bind:this={caixa}>{@render children()}</div>{/key}{/if}
</div>

<style>
  .palco {
    position: relative;
  }
  .casa {
    position: relative;
    height: max(420px, calc(100dvh - 424px));
    border-radius: 18px;
    touch-action: pan-y;
  }
  .simples .casa {
    height: max(380px, calc(100dvh - 330px));
  }
  .sem3d .casa {
    height: auto;
    padding: 30px 0;
  }
  .aviso {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--tinta-2);
    pointer-events: none;
    text-align: center;
  }
  .sem3d .aviso {
    position: static;
  }
  .fios,
  .margem,
  .numeros {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    transition: opacity 220ms;
  }
  .some {
    opacity: 0;
    visibility: hidden;
  }
  path {
    fill: none;
    stroke: var(--tinta-3);
    stroke-width: 1.3;
  }
  path.critico {
    stroke: var(--critico);
  }
  path.atencao {
    stroke: var(--atencao);
  }
  path.feito {
    stroke: var(--feito);
  }
  .fio {
    stroke: var(--ambar);
    stroke-width: 2;
  }
  .rot {
    position: absolute;
    left: 0;
    top: 0;
    pointer-events: auto;
  }
  .rot span {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 46px;
    max-width: 230px;
    padding: 6px 14px 6px 7px;
    border: 1px solid var(--linha);
    border-radius: 14px;
    background: #fff;
    box-shadow: 0 8px 20px -10px rgb(27 23 18 / 0.3);
    animation: sobe 420ms calc(500ms + var(--i) * 70ms) var(--curva) backwards;
    transition: transform 220ms var(--curva), border-color 220ms;
  }
  .rot:hover:not(:disabled) span {
    transform: translateY(-2px);
    border-color: var(--linha-forte);
  }
  .rot i {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 9px;
    background: var(--nevoa);
    color: var(--tinta-2);
  }
  .rot.critico i {
    background: var(--critico-suave);
    color: var(--critico);
  }
  .rot.atencao i {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .rot.feito i {
    background: var(--feito-suave);
    color: var(--feito);
  }
  .rot b {
    font-size: 19px;
    font-weight: 600;
  }
  .rot small {
    font-size: 13.5px;
    line-height: 1.25;
    color: var(--tinta-2);
  }
  .simples .rot small {
    font-size: 16px;
    color: var(--tinta);
    font-weight: 600;
  }
  .numeros {
    opacity: 0;
  }
  .numeros span,
  .dica {
    position: absolute;
    left: 0;
    top: 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--tinta-2);
  }
  .dica {
    padding: 3px 9px;
    border-radius: 8px;
    background: var(--tinta);
    color: #fff;
    transform: translate(12px, -34px);
    pointer-events: none;
  }
  .vistas {
    position: absolute;
    left: 50%;
    top: 0;
    transform: translateX(-50%);
    transition: opacity 180ms;
  }
  .lentes {
    position: absolute;
    left: 0;
    bottom: 0;
    display: flex;
    gap: 6px;
  }
  .ligado {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .caixa {
    position: absolute;
    left: 0;
    top: 0;
    z-index: 2;
    width: 372px;
  }
  .sem3d .caixa {
    position: relative;
    margin: 0 auto 16px;
  }
  @media (max-width: 900px) {
    .casa {
      height: max(340px, 46dvh);
    }
    .caixa {
      position: static;
      width: auto;
      max-width: 520px;
      margin: 12px auto;
    }
  }
  @media (max-width: 620px) {
    .rot span {
      gap: 6px;
      max-width: 128px;
      min-height: 44px;
      padding: 4px 9px 4px 5px;
    }
    .rot i {
      width: 26px;
      height: 26px;
    }
    .rot b {
      font-size: 16px;
    }
    .rot small {
      font-size: 12.5px;
    }
    .simples .rot small {
      font-size: 14px;
    }
  }
</style>
