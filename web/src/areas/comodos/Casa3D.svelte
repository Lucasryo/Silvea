<script lang="ts">
  import { untrack } from 'svelte';
  import { abertosEm, type Achado } from '../mapas/regra';
  import { aparece, COMODOS, comodoDe, estadoDos, fundo, MEIO, MOVEIS, noChao, ondeCaiu, PAREDES, projeta, type Caixa, type ComodoId, type Olho } from './regra';

  /** A casa aberta por cima. Arrastar gira, tocar num cômodo chega perto. O móvel do risco acende, e o que se resolve muda a casa. */
  interface Props { itens: Achado[]; vez: ComodoId | null; onvez: (c: ComodoId | null) => void }
  const { itens, vez, onvez }: Props = $props();
  const calmo = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const CHAO = '#ffffff', TONS = ['#fafaf9', '#f3f3f1', '#e4e4e0', '#c4c4bf'], AMBAR = [249, 181, 43];
  let tela = $state<HTMLCanvasElement>();
  let larg = $state(0);
  const alt = $derived(Math.round(Math.max(300, Math.min(520, larg * 0.72))));
  const perto = $derived(larg / 11.4);
  /** O que se vê agora; ele corre atrás do que se pediu. */
  let giro = $state(0.62);
  let zoom = $state(1);
  let foco = $state.raw({ ...MEIO });
  let olha = $state<ComodoId | null>(null);
  const olho = $derived<Olho>({ giro, alto: 0.72, escala: perto * zoom, cx: foco.x, cy: foco.y, mx: larg / 2, my: alt / 2 + perto * 0.35 });
  const estado = $derived(estadoDos(itens));
  const caixas = $derived([...PAREDES, ...MOVEIS.filter((b) => aparece(b, estado))]);
  const alvo = $derived.by(() => { if (!vez) return { x: MEIO.x, y: MEIO.y, z: 1 }; const [x, y, l, f] = comodoDe(vez).chao; return { x: x + l / 2, y: y + f / 2, z: 1.75 }; });
  $effect(() => {
    const a = alvo;
    if (calmo) { foco = { x: a.x, y: a.y }; zoom = a.z; return; }
    let q = 0;
    // Só o pedido recomeça a ida. O passo escreve no foco: se ele contasse aqui, a casa se redesenharia para sempre.
    const de = untrack(() => ({ ...foco, z: zoom })), comeca = performance.now();
    const passo = (t: number): void => {
      const k = Math.min(1, (t - comeca) / 520), s = 1 - (1 - k) ** 4;
      foco = { x: de.x + (a.x - de.x) * s, y: de.y + (a.y - de.y) * s };
      zoom = de.z + (a.z - de.z) * s;
      if (k < 1) q = requestAnimationFrame(passo);
    };
    q = requestAnimationFrame(passo);
    return () => cancelAnimationFrame(q);
  });
  const mistura = (hex: string, quanto: number, sombra: number): string => {
    const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
    return `rgb(${c.map((v, i) => Math.round((v + (AMBAR[i]! - v) * quanto) * sombra)).join(' ')})`;
  };
  function face(g: CanvasRenderingContext2D, o: Olho, p: [number, number, number][], cor: string, linha: string): void {
    g.beginPath();
    p.forEach((q, i) => { const r = projeta(o, ...q); if (i) g.lineTo(r.x, r.y); else g.moveTo(r.x, r.y); });
    g.closePath();
    g.fillStyle = cor;
    g.fill();
    g.strokeStyle = linha;
    g.stroke();
  }
  function caixa(g: CanvasRenderingContext2D, o: Olho, b: Caixa): void {
    const { x, y, z } = b, X = x + b.l, Y = y + b.f, Z = z + b.a;
    const quente = b.tipo && !b.so && estado.get(`${b.c}/${b.tipo}`) === 'aberto' ? 0.9 : b.so ? 1 : 0;
    const cor = TONS[b.tom]!, linha = quente ? 'rgb(150 96 10 / .55)' : 'rgb(23 24 26 / .13)', c = Math.cos(o.giro), s = Math.sin(o.giro);
    // Dos quatro lados, só os dois virados para quem olha.
    if (c > 0) face(g, o, [[x, Y, z], [X, Y, z], [X, Y, Z], [x, Y, Z]], mistura(cor, quente, 0.95), linha);
    else face(g, o, [[x, y, z], [X, y, z], [X, y, Z], [x, y, Z]], mistura(cor, quente, 0.95), linha);
    if (s > 0) face(g, o, [[X, y, z], [X, Y, z], [X, Y, Z], [X, y, Z]], mistura(cor, quente, 0.88), linha);
    else face(g, o, [[x, y, z], [x, Y, z], [x, Y, Z], [x, y, Z]], mistura(cor, quente, 0.88), linha);
    face(g, o, [[x, y, Z], [X, y, Z], [X, Y, Z], [x, Y, Z]], mistura(cor, quente, 1), linha);
  }
  $effect(() => {
    const g = tela?.getContext('2d');
    if (!g || !larg) return;
    const d = Math.min(2, devicePixelRatio || 1), o = olho;
    tela!.width = larg * d;
    tela!.height = alt * d;
    g.scale(d, d);
    g.lineJoin = 'round';
    g.lineWidth = 1;
    for (const c of COMODOS) {
      const [x, y, l, f] = c.chao, escuro = estado.get(`${c.v}/escuro`) === 'aberto', aqui = c.v === vez, em = c.v === olha;
      const fora = c.v === 'entrada' || c.v === 'quintal';
      // Pouca luz aparece como pouca luz: o chão do cômodo escurece.
      face(g, o, [[x, y, 0], [x + l, y, 0], [x + l, y + f, 0], [x, y + f, 0]], mistura(escuro ? '#b9b9b5' : fora ? '#f1f1ef' : CHAO, aqui && !escuro ? 0.2 : em ? 0.13 : 0, 1), aqui || em ? '#a9791a' : 'rgb(23 24 26 / .2)');
    }
    for (const b of [...caixas].sort((p, q) => fundo(o, p) - fundo(o, q))) caixa(g, o, b);
  });
  let pega: { x: number; giro: number; andou: boolean } | null = null;
  function desce(e: PointerEvent): void {
    pega = { x: e.clientX, giro, andou: false };
    tela!.setPointerCapture(e.pointerId);
  }
  const aqui = (e: PointerEvent): ComodoId | null => { const r = tela!.getBoundingClientRect(); return ondeCaiu(noChao(olho, e.clientX - r.left, e.clientY - r.top)); };
  function move(e: PointerEvent): void {
    if (!pega) return void (olha = e.pointerType === 'mouse' ? aqui(e) : null);
    if (Math.abs(e.clientX - pega.x) > 5) pega.andou = true;
    if (pega.andou) giro = pega.giro - (e.clientX - pega.x) / 160;
  }
  function solta(e: PointerEvent): void {
    if (pega && !pega.andou) { const c = aqui(e); onvez(c === vez ? null : c); }
    pega = null;
  }
  const etiquetas = $derived(COMODOS.map((c) => ({ c, n: abertosEm(itens, c.v).length, p: projeta(olho, c.chao[0] + c.chao[2] / 2, c.chao[1] + c.chao[3] / 2, vez === c.v ? 1.5 : 0.95) })).sort((p, q) => p.p.y - q.p.y));
</script>

<div class="casa" bind:clientWidth={larg} style:height="{alt}px">
  <canvas bind:this={tela} style:width="{larg}px" style:height="{alt}px" onpointerdown={desce} onpointermove={move} onpointerup={solta} onpointercancel={() => (pega = null)} onpointerleave={() => (olha = null)} aria-hidden="true"></canvas>
  {#each etiquetas as x (x.c.v)}
    <button class={['nome', { vez: vez === x.c.v, tem: x.n }]} hidden={(vez !== null && vez !== x.c.v) || x.p.x < 10 || x.p.x > larg - 10} style:transform="translate({x.p.x}px, {x.p.y}px) translate(-50%, -50%)" aria-pressed={vez === x.c.v} aria-label="{x.c.t}{x.n ? `, ${x.n} ${x.n === 1 ? 'risco aberto' : 'riscos abertos'}` : ''}" onpointerenter={() => (olha = x.c.v)} onclick={() => onvez(vez === x.c.v ? null : x.c.v)}>{x.c.t}{#if x.n}<b>{x.n}</b>{/if}</button>
  {/each}
  <div class="gira"><button class="bt" onclick={() => (giro -= Math.PI / 4)}>Girar</button>{#if vez}<button class="bt" onclick={() => onvez(null)}>Ver a casa toda</button>{/if}</div>
</div>

<style>
  .casa {
    position: relative;
    overflow: hidden;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  canvas {
    display: block;
    cursor: grab;
    touch-action: pan-y;
  }
  canvas:active {
    cursor: grabbing;
  }
  .nome {
    position: absolute;
    top: 0;
    left: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 26px;
    padding: 2px 9px;
    border: 1px solid var(--linha-forte);
    border-radius: 13px;
    background: color-mix(in srgb, var(--papel) 94%, transparent);
    font-size: 12.5px;
    white-space: nowrap;
  }
  .nome[hidden] {
    display: none;
  }
  .nome:hover,
  .nome.vez {
    border-color: var(--tinta);
  }
  .nome.tem {
    font-weight: 600;
  }
  .nome b {
    min-width: 18px;
    margin-right: -5px;
    border-radius: 9px;
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 12px;
    line-height: 18px;
    text-align: center;
  }
  @media (pointer: coarse) {
    .nome::after {
      content: '';
      position: absolute;
      inset: -9px -4px;
    }
  }
  .gira {
    position: absolute;
    right: 10px;
    bottom: 10px;
    display: flex;
    gap: 6px;
  }
</style>
