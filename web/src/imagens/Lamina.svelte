<script lang="ts" module>
  export type Ferramenta = 'brilho' | 'mover' | 'distancia' | 'angulo' | 'elipse' | 'nota';
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { pincel, type Pincel } from './pinta';
  import { aproxima, conta, diz, estica, mapa, paraImagem, paraTela, rotulo, type Janela, type Olho } from './regra';
  import type { Marca, Ponto, TipoMarca } from './tipos';
  import type { Vista } from './vista.svelte';

  /**
   * Metade do palco, ou ele inteiro: a imagem, as medidas em cima e os gestos. Um dedo faz o que a ferramenta diz, dois
   * aproximam e movem, e a roda passa os quadros.
   */
  interface Rascunho { tipo: TipoMarca; pontos: Ponto[] }
  interface Props {
    v: Vista;
    ferramenta: Ferramenta;
    rascunho: Rascunho | null;
    marcas: Marca[];
    acesa: string;
    nome: string;
    onolho: (o: Olho) => void;
    onjanela: (j: Janela) => void;
    onpega: () => void;
    onrascunho: (r: Rascunho | null) => void;
    onpassa: (d: number) => void;
    onmarca: (m: Marca) => void;
  }
  const { v, ferramenta, rascunho, marcas, acesa, nome, onolho, onjanela, onpega, onrascunho, onpassa, onmarca }: Props = $props();

  let caixa = $state<HTMLDivElement>();
  let tela = $state<HTMLCanvasElement>();
  let tam = $state({ w: 0, h: 0 });
  let papel = $state(false);
  let p = $state.raw<Pincel | null>(null);
  $effect(() => {
    const o = new ResizeObserver(([e]) => (tam = { w: e!.contentRect.width, h: e!.contentRect.height }));
    o.observe(caixa!);
    return () => o.disconnect();
  });
  $effect(() => {
    if (!tela) return;
    const t = tela;
    let novo: Pincel;
    try {
      novo = pincel(t, papel);
    } catch {
      papel = true;
      return;
    }
    p = novo;
    // A placa caiu: o papel assume, sem perder onde a pessoa estava.
    const caiu = (e: Event): void => {
      e.preventDefault();
      papel = true;
    };
    t.addEventListener('webglcontextlost', caiu);
    return () => {
      t.removeEventListener('webglcontextlost', caiu);
      novo.larga();
    };
  });
  const w = $derived(v.atual?.w ?? v.dados.colunas ?? 1);
  const h = $derived(v.atual?.h ?? v.dados.linhas ?? 1);
  const m = $derived(mapa(v.olho, w, h, estica(v.dados), { w: tam.w || 1, h: tam.h || 1 }));
  let naPlaca: unknown = null;
  let onde: Pincel | null = null;
  $effect(() => {
    const q = v.atual, x = p, j = { mapa: m, c: v.janela.c, l: v.janela.l, avesso: v.avesso, liso: v.olho.zoom < 6 };
    if (!q || !x || !tam.w) return;
    const k = Math.min(devicePixelRatio || 1, 2), [tw, th] = [Math.round(tam.w * k), Math.round(tam.h * k)];
    if (tela!.width !== tw || tela!.height !== th) [tela!.width, tela!.height] = [tw, th];
    if (naPlaca !== q || onde !== x) {
      try {
        x.poe(q, v.dados);
      } catch {
        papel = true;
        return;
      }
      [naPlaca, onde] = [q, x];
    }
    x.desenha(j);
  });

  // Gestos.
  const mede = $derived(ferramenta !== 'brilho' && ferramenta !== 'mover');
  const dedos = new Map<number, Ponto>();
  let gesto: { q: 'brilho' | 'mover' | 'pinca' | 'mede' | 'ponta'; de: Ponto; olho: Olho; c: number; l: number; ponta?: number; mexeu: boolean } | null = null;
  const aqui = (e: PointerEvent | WheelEvent): Ponto => {
    const r = caixa!.getBoundingClientRect();
    return [e.clientX - r.x, e.clientY - r.y];
  };
  const dentro = ([x, y]: Ponto): Ponto => [Math.max(0, Math.min(w, x)), Math.max(0, Math.min(h, y))];
  function desce(e: PointerEvent): void {
    if (!v.atual) return;
    onpega();
    dedos.set(e.pointerId, aqui(e));
    caixa!.setPointerCapture(e.pointerId);
    const base = { de: aqui(e), olho: v.olho, c: v.janela.c, l: v.janela.l, mexeu: false };
    if (dedos.size === 2) {
      // O segundo dedo muda de ideia: o que o primeiro começou não vale.
      if (gesto?.q === 'mede') onrascunho(null);
      const [a, b] = [...dedos.values()] as [Ponto, Ponto];
      gesto = { ...base, q: 'pinca', de: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2] };
      larga0 = Math.hypot(a[0] - b[0], a[1] - b[1]);
      return;
    }
    if (dedos.size > 2) return;
    const ponta = (e.target as Element).closest<HTMLElement>('[data-ponta]')?.dataset.ponta;
    if (ponta !== undefined) gesto = { ...base, q: 'ponta', ponta: +ponta };
    else if (e.button === 1 || e.button === 2 || ferramenta === 'mover') gesto = { ...base, q: 'mover' };
    else if (!mede) gesto = { ...base, q: 'brilho' };
    else {
      const i = dentro(paraImagem(m, aqui(e))), t = ferramenta as TipoMarca;
      // O ângulo tem três pontas: a primeira linha se arrasta, e a outra perna sai do toque seguinte.
      if (t === 'angulo' && rascunho?.tipo === 'angulo' && rascunho.pontos.length === 2) onrascunho({ tipo: t, pontos: [...rascunho.pontos, i] });
      else onrascunho({ tipo: t, pontos: t === 'nota' ? [i] : [i, i] });
      gesto = { ...base, q: 'mede' };
    }
    e.preventDefault();
  }
  let larga0 = 1;
  let pinta = 0;
  function anda(e: PointerEvent): void {
    if (!gesto || !dedos.has(e.pointerId)) return;
    const a = aqui(e);
    dedos.set(e.pointerId, a);
    const g = gesto, [dx, dy] = [a[0] - g.de[0], a[1] - g.de[1]];
    if (Math.abs(dx) + Math.abs(dy) > 3) g.mexeu = true;
    cancelAnimationFrame(pinta);
    pinta = requestAnimationFrame(() => {
      if (g.q === 'pinca') {
        const d = [...dedos.values()];
        if (d.length < 2) return;
        const [x, y] = d as [Ponto, Ponto], meio: Ponto = [(x[0] + y[0]) / 2, (x[1] + y[1]) / 2];
        const o = aproxima(g.olho, Math.hypot(x[0] - y[0], x[1] - y[1]) / (larga0 || 1), g.de, tam);
        onolho({ ...o, x: o.x + meio[0] - g.de[0], y: o.y + meio[1] - g.de[1] });
      } else if (g.q === 'mover') onolho({ ...g.olho, x: g.olho.x + dx, y: g.olho.y + dy });
      else if (g.q === 'brilho') {
        // Para o lado, contraste. Para cima, mais claro. O passo segue o tamanho da janela de agora.
        const l = Math.max(1, g.l * Math.exp(dx / 260));
        onjanela({ c: g.c + ((dy * g.l) / 420) * (v.avesso ? -1 : 1), l });
      } else if (rascunho) {
        const i = dentro(paraImagem(m, a)), pts = [...rascunho.pontos];
        pts[g.q === 'ponta' ? g.ponta! : pts.length - 1] = i;
        onrascunho({ ...rascunho, pontos: pts });
      }
    });
  }
  function sobe(e: PointerEvent): void {
    dedos.delete(e.pointerId);
    const g = gesto;
    if (!g) return;
    if (g.q === 'pinca') {
      if (!dedos.size) gesto = null;
      return;
    }
    gesto = null;
    // Só tocou, sem arrastar: uma medida de tamanho nenhum não é medida.
    if (g.q === 'mede' && !g.mexeu && rascunho && rascunho.tipo !== 'nota' && !(rascunho.tipo === 'angulo' && rascunho.pontos.length === 3)) onrascunho(null);
  }
  let soma = 0;
  function roda(e: WheelEvent): void {
    e.preventDefault();
    onpega();
    if (e.ctrlKey || e.metaKey || (v.n === 1 && v.imagens.length === 1)) return onolho(aproxima(v.olho, Math.exp(-e.deltaY / 300), aqui(e), tam));
    soma += e.deltaY;
    if (Math.abs(soma) < 30) return;
    onpassa(Math.sign(soma));
    soma = 0;
  }
  $effect(() => {
    const c = caixa!;
    c.addEventListener('wheel', roda, { passive: false });
    return () => c.removeEventListener('wheel', roda);
  });
  /** No teclado, cada ponta é um botão: as setas andam um ponto da imagem, e com Shift dez. */
  function setas(e: KeyboardEvent, i: number): void {
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (!d || !rascunho) return;
    e.preventDefault();
    e.stopPropagation();
    const k = e.shiftKey ? 10 : 1, pts = [...rascunho.pontos];
    // A seta segue a tela, mesmo com a imagem girada.
    const [a, b] = [paraImagem(m, [0, 0]), paraImagem(m, [d[0]!, d[1]!])], t = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
    pts[i] = dentro([pts[i]![0] + ((b[0] - a[0]) / t) * k, pts[i]![1] + ((b[1] - a[1]) / t) * k]);
    onrascunho({ ...rascunho, pontos: pts });
  }
  /** Sem mouse nem dedo: a medida nasce no meio da imagem, e a pessoa leva as pontas. */
  export function nasceNoMeio(t: TipoMarca): void {
    const c = paraImagem(m, [tam.w / 2, tam.h / 2]), k = Math.min(w, h) / 8;
    const pts: Record<TipoMarca, Ponto[]> = { nota: [c], distancia: [[c[0] - k, c[1]], [c[0] + k, c[1]]], elipse: [[c[0] - k, c[1] - k], [c[0] + k, c[1] + k]], angulo: [[c[0] - k, c[1] - k], c, [c[0] + k, c[1] - k]] };
    onrascunho({ tipo: t, pontos: pts[t].map(dentro) });
    setTimeout(() => caixa?.querySelector<HTMLElement>('[data-ponta]')?.focus());
  }
  export function perto(vezes: number): void {
    onolho(aproxima(v.olho, vezes, [tam.w / 2, tam.h / 2], tam));
  }

  const noQuadro = $derived(marcas.filter((x) => x.instancia_id === v.imagem?.id && x.quadro === v.q));
  interface Traco { id: string; tipo: TipoMarca; t: Ponto[]; texto: string; em: Ponto; m: Marca | null }
  const tracos = $derived.by<Traco[]>(() => {
    const um = (id: string, tipo: TipoMarca, pts: Ponto[], texto: string, x: Marca | null): Traco => {
      const t = pts.map((q) => paraTela(m, q));
      const ult = t.reduce((a, b) => (b[0] > a[0] ? b : a));
      return { id, tipo, t, texto, em: [Math.min(ult[0] + 10, Math.max(8, tam.w - 8 - texto.length * 7.2)), Math.max(18, Math.min(tam.h - 10, ult[1] - 8))], m: x };
    };
    const r = rascunho && untrack(() => rascunho), l = noQuadro.map((x) => um(x.id, x.tipo, x.pontos, rotulo(x), x));
    if (r) {
      const c = conta(r.tipo, v.dados, r.pontos);
      l.push(um('rascunho', r.tipo, r.pontos, r.tipo === 'nota' ? '' : r.tipo === 'angulo' && r.pontos.length < 3 ? 'toque na outra perna' : diz(c?.valor ?? null, c?.unidade ?? null), null));
    }
    return l;
  });
  /** A elipse segue os eixos da tela, e o giro é sempre de quarto em quarto de volta. */
  const partesDaElipse = (t: Traco): { cx: number; cy: number; rx: number; ry: number } => {
    const [a, b] = t.t as [Ponto, Ponto];
    return { cx: (a[0] + b[0]) / 2, cy: (a[1] + b[1]) / 2, rx: Math.abs(b[0] - a[0]) / 2, ry: Math.abs(b[1] - a[1]) / 2 };
  };
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class={['lamina', ferramenta, { pronta: v.atual }]} bind:this={caixa} role="img" aria-label={nome} onpointerdown={desce} onpointermove={anda} onpointerup={sobe} onpointercancel={sobe} oncontextmenu={(e) => e.preventDefault()} ondblclick={() => mede || onolho({ ...v.olho, zoom: 1, x: 0, y: 0 })}>
  {#key papel}<canvas bind:this={tela} data-pincel={p?.nome}></canvas>{/key}
  {#if v.atual}
    <svg aria-hidden="true">
      {#each tracos as t (t.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <g class={{ acesa: acesa === t.id || !t.m, minha: t.m?.minha }} onpointerdown={(e) => { if (t.m && !mede) { e.stopPropagation(); onmarca(t.m); } }}>
          {#each ['sombra', 'traco'] as c (c)}
            {#if t.tipo === 'elipse'}<ellipse class={c} {...partesDaElipse(t)} />
            {:else if t.tipo === 'nota'}<circle class={c} cx={t.t[0]![0]} cy={t.t[0]![1]} r="5" />
            {:else}<polyline class={c} points={t.t.map((x) => x.join(',')).join(' ')} />{/if}
          {/each}
          {#if t.tipo === 'distancia'}{#each t.t as x, i (i)}<circle class="fim" cx={x[0]} cy={x[1]} r="2.5" />{/each}{/if}
          {#if t.texto}<text x={t.em[0]} y={t.em[1]}>{t.texto}</text>{/if}
        </g>
      {/each}
    </svg>
    {#if rascunho}{#each rascunho.pontos as x, i (i)}{const t = $derived(paraTela(m, x))}<button class="ponta" data-ponta={i} style:left="{t[0]}px" style:top="{t[1]}px" aria-label="Ponta {i + 1}. As setas levam um ponto, com Shift dez." onkeydown={(e) => setas(e, i)}></button>{/each}{/if}
  {/if}
</div>

<style>
  .lamina {
    position: relative;
    min-width: 0;
    min-height: 0;
    height: 100%;
    overflow: hidden;
    background: #000;
    touch-action: none;
    user-select: none;
    -webkit-user-select: none;
    outline: none;
    cursor: crosshair;
  }
  .brilho {
    cursor: ns-resize;
  }
  .mover {
    cursor: grab;
  }
  .mover:active {
    cursor: grabbing;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    transition: opacity 180ms;
  }
  .pronta canvas {
    opacity: 1;
  }
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: hidden;
  }
  .traco,
  .sombra {
    fill: none;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .sombra {
    stroke: rgb(0 0 0 / 0.65);
    stroke-width: 4;
  }
  .traco {
    stroke: #f1f1ef;
    stroke-width: 1.5;
  }
  .minha .traco {
    stroke: #ffd98a;
  }
  .acesa .traco {
    stroke: var(--cor);
    stroke-width: 2.25;
  }
  .fim {
    fill: #f1f1ef;
  }
  .minha .fim {
    fill: #ffd98a;
  }
  .acesa .fim {
    fill: var(--cor);
  }
  text {
    fill: #fff;
    font-size: 13px;
    font-weight: 600;
    paint-order: stroke;
    stroke: rgb(0 0 0 / 0.8);
    stroke-width: 4px;
    stroke-linejoin: round;
  }
  .acesa text {
    fill: var(--cor);
  }
  .ponta {
    position: absolute;
    width: 32px;
    height: 32px;
    margin: -16px 0 0 -16px;
    border-radius: 50%;
    cursor: move;
    touch-action: none;
  }
  .ponta::after {
    content: '';
    position: absolute;
    inset: 9px;
    border: 2px solid var(--cor);
    border-radius: 50%;
    background: rgb(0 0 0 / 0.35);
    transition: inset 180ms var(--curva);
  }
  .ponta:hover::after,
  .ponta:active::after {
    inset: 5px;
  }
  .ponta:focus-visible {
    outline-color: var(--cor);
    outline-offset: -4px;
  }
  @media (pointer: coarse) {
    .ponta {
      width: 44px;
      height: 44px;
      margin: -22px 0 0 -22px;
    }
    .ponta::after {
      inset: 14px;
    }
  }
</style>
