<script lang="ts">
  import { tick } from 'svelte';
  import type { Frase } from '../nucleo/tipos';
  import { semAcento } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { andou, origemDe, type Origem } from '../pecas/lugar';
  import { ordemDe, pontua } from './ditado';
  import { barraEm, lacunas, pedacos, proximaLacuna, type Achado, type Pedaco } from './evolucao';

  /** O texto que cresce. Por cima, o campo de verdade; por baixo, o espelho com cor, lacuna e frase entendida. */
  interface Props {
    texto: string;
    achados: (Achado & { feito: boolean; sub: string })[];
    frases: Pick<Frase, 'atalho' | 'texto'>[];
    /** O que a voz está ouvindo agora: aparece em cinza onde vai entrar. */
    parcial?: string;
    convite?: string;
    onescreve: (t: string) => void;
    onachado: (a: Achado, de: Origem) => void;
    onignora: (a: Achado) => void;
  }
  const { texto, achados, frases, parcial = '', convite = '', onescreve, onachado, onignora }: Props = $props();
  let campo: HTMLTextAreaElement;
  let espelho: HTMLDivElement;
  let grade: HTMLDivElement;
  let margem: HTMLDivElement;
  let barra = $state<{ de: number; ate: number; busca: string; x: number; y: number; cima: boolean } | null>(null);
  let vez = $state(0);
  let fios = $state.raw<{ k: string; d: string; feito: boolean }[]>([]);
  let postos = $state.raw<Record<string, number>>({});
  /** A folha cresce se a margem tiver mais cartões que linhas. */
  let pe = $state(0);
  interface Seg { t: string; tom: Pedaco['tom'] | 'parcial'; de: number }
  const segs = $derived.by(() => {
    let de = 0;
    let falta = parcial;
    const cursor = falta ? campo.selectionStart : 0;
    return pedacos(texto, achados).flatMap((g): Seg[] => {
      const x = { ...g, de };
      de += g.t.length;
      if (!falta || cursor > de) return [x];
      const n = cursor - x.de;
      const meio: Seg = { t: pontua(falta, texto.slice(0, cursor)), tom: 'parcial', de: -1 };
      falta = '';
      return [{ ...x, t: g.t.slice(0, n) }, meio, { ...x, t: g.t.slice(n), de: cursor }].filter((q) => q.t);
    });
  });
  const achadas = $derived.by(() => {
    if (!barra) return [];
    const b = semAcento(barra.busca);
    const peso = (f: { atalho: string; texto: string }): number => (f.atalho.startsWith(b) ? 0 : semAcento(` ${f.texto}`).includes(` ${b}`) ? 1 : 2);
    return frases.filter((f) => peso(f) < 2).sort((x, y) => peso(x) - peso(y)).slice(0, 7);
  });
  const id = $props.id();

  /** Troca um trecho pelo caminho que o navegador sabe desfazer com Ctrl Z. */
  function troca(de: number, ate: number, novo: string): void {
    campo.focus({ preventScroll: true });
    campo.setSelectionRange(de, ate);
    if (!document.execCommand('insertText', false, novo)) {
      campo.setRangeText(novo, de, ate, 'end');
      onescreve(campo.value);
    }
    const l = lacunas(novo)[0];
    if (l) campo.setSelectionRange(de + l[0], de + l[1]);
  }
  export function insere(novo: string): void {
    const c = campo.selectionEnd;
    const cola = c > 0 && !/\s$/.test(campo.value.slice(0, c)) ? ' ' : '';
    troca(campo.selectionStart, c, cola + novo);
  }
  export function tudo(novo: string): void {
    troca(0, campo.value.length, novo);
  }
  export function selecao(): string {
    return campo.value.slice(campo.selectionStart, campo.selectionEnd).trim();
  }
  function mostra(de: number, ate = de): void {
    campo.focus({ preventScroll: true });
    campo.setSelectionRange(de, ate);
    const r = ondeFica(de);
    if (r && (r.y < 120 || r.y > innerHeight - 160)) scrollBy({ top: r.y - innerHeight / 2, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
  /** `desde`: procura a partir dali, e não do cursor. O modelo que acabou de entrar começa na primeira lacuna dele. */
  export function lacuna(volta = false, desde?: number): void {
    const l = proximaLacuna(campo.value, desde ?? campo.selectionEnd, volta);
    if (l) mostra(...l);
  }
  /** A consulta abriu: o cursor já está no texto, sem rolar a tela. */
  export function entra(): void {
    campo.focus({ preventScroll: true });
    campo.setSelectionRange(campo.value.length, campo.value.length);
  }
  export function noFim(): void {
    mostra(campo.value.length);
  }
  let ultimo: { de: number; novo: string; velho: string } | null = null;
  /** A fala entra onde está o cursor, ou no lugar da lacuna marcada. */
  export function dita(bruto: string): void {
    const o = ordemDe(bruto);
    if (o === 'lacuna') return lacuna();
    if (o === 'apaga') {
      const u = ultimo;
      ultimo = null;
      if (u && campo.value.slice(u.de, u.de + u.novo.length) === u.novo) poeFala(u.de, u.de + u.novo.length, u.velho);
      return;
    }
    const [de, ate] = [campo.selectionStart, campo.selectionEnd];
    const novo = pontua(bruto, campo.value.slice(0, de), campo.value.slice(ate));
    if (!novo) return;
    ultimo = { de, novo, velho: campo.value.slice(de, ate) };
    poeFala(de, ate, novo);
  }
  function poeFala(de: number, ate: number, novo: string): void {
    // Com o cursor na folha, entra como digitado e o Ctrl Z desfaz. Fora dela, não rouba o lugar de onde a pessoa está.
    if (document.activeElement === campo) return troca(de, ate, novo);
    campo.setRangeText(novo, de, ate, 'end');
    onescreve(campo.value);
  }
  /** Onde fica na janela a letra desta posição, medida no espelho. */
  function ondeFica(pos: number): { x: number; y: number } | null {
    let resta = pos;
    for (const no of espelho.querySelectorAll('[data-t]')) {
      const t = no.firstChild as Text | null;
      const n = t?.length ?? 0;
      if (t && resta <= n) {
        const r = document.createRange();
        r.setStart(t, resta);
        r.setEnd(t, resta);
        const q = r.getClientRects()[0] ?? no.getBoundingClientRect();
        return { x: q.left, y: q.bottom };
      }
      resta -= n;
    }
    return null;
  }
  function confereBarra(): void {
    const b = campo.selectionStart === campo.selectionEnd ? barraEm(campo.value, campo.selectionEnd) : null;
    if (!b) return void (barra = null);
    vez = barra?.busca === b.busca ? vez : 0;
    void tick().then(() => {
      const r = ondeFica(b.de);
      const g = grade.getBoundingClientRect();
      if (r) barra = { ...b, x: Math.min(r.x - g.x, Math.max(0, g.width - 340)), y: r.y - g.y, cima: r.y > innerHeight - 380 };
    });
  }
  function usa(f: Pick<Frase, 'texto'>): void {
    const b = barra;
    barra = null;
    if (b) troca(b.de, b.ate, f.texto);
  }
  function tecla(e: KeyboardEvent): void {
    if (barra && achadas.length) {
      const d = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
      if (d) {
        e.preventDefault();
        vez = (vez + d + achadas.length) % achadas.length;
        return;
      }
      if ((e.key === 'Enter' && !e.isComposing) || e.key === 'Tab') {
        e.preventDefault();
        return usa(achadas[vez] ?? achadas[0]!);
      }
    }
    if (e.key === 'Escape' && barra) {
      e.preventDefault();
      barra = null;
    }
  }

  /** Cada cartão da margem fica na altura da sua frase; se dois brigam, o de baixo desce. */
  function arruma(): void {
    const larga = getComputedStyle(margem).position === 'absolute';
    if (!larga) {
      fios = [];
      pe = 0;
      postos = {};
      return;
    }
    const g = grade.getBoundingClientRect();
    const novo: typeof fios = [];
    const alto: Record<string, number> = {};
    let y0 = -4;
    for (const a of achados) {
      const s = espelho.querySelector(`[data-de="${a.de}"]`);
      const r = s && [...s.getClientRects()].at(-1);
      if (!r) continue;
      const meio = r.bottom - g.y - 2;
      const y = Math.max(y0, meio - 32);
      y0 = y + 60;
      alto[a.chave] = y;
      const x1 = r.right - g.x;
      const x2 = margem.offsetLeft;
      // Corre por baixo da linha até sair do texto e só então sobe para o cartão.
      const x0 = Math.max(x1, espelho.offsetWidth);
      novo.push({ k: a.chave, feito: a.feito, d: `M${x1} ${meio}H${x0}C${(x0 + x2) / 2} ${meio} ${(x0 + x2) / 2} ${y + 26} ${x2} ${y + 26}` });
    }
    fios = novo;
    pe = y0;
    postos = alto;
  }
  $effect(() => {
    void segs;
    void achados;
    void tick().then(arruma);
  });
  $effect(() => {
    const o = new ResizeObserver(arruma);
    o.observe(grade);
    // A primeira nota estreita o texto, e a linha quebra de novo: o fio mede a quebra que ficou.
    o.observe(espelho);
    return () => o.disconnect();
  });
</script>

<div class={['grade', { com: achados.length }]} bind:this={grade} style:min-height="{pe}px">
  <div class="escrita">
    <div class="espelho" bind:this={espelho} aria-hidden="true">
      {#each segs as g, i (i)}<span class={g.tom} data-t={g.tom === 'parcial' ? undefined : ''} data-de={g.tom === 'achado' || g.tom === 'feito' ? g.de : undefined}>{g.t}</span>{/each}
    </div>
    <textarea
      bind:this={campo}
      value={texto}
      spellcheck="true"
      placeholder={parcial ? '' : convite}
      aria-label="Evolução. F2 leva à próxima lacuna, barra abre as frases."
      aria-controls={barra ? id : undefined}
      aria-activedescendant={barra && achadas.length ? `${id}-${vez}` : undefined}
      oninput={() => { onescreve(campo.value); confereBarra(); }}
      onkeydown={tecla}
      onkeyup={(e) => (e.key === 'ArrowLeft' || e.key === 'ArrowRight') && confereBarra()}
      onblur={() => (barra = null)}
      maxlength="50000"
    ></textarea>
  </div>
  <svg class="fios" aria-hidden="true">{#each fios as f (f.k)}<path d={f.d} class={{ feito: f.feito }} />{/each}</svg>
  <div class="margem" bind:this={margem} role="group" aria-label="Do que você escreveu">
    {#each achados as a (a.chave)}
      <div class={['nota', { feito: a.feito }]} style:--y="{postos[a.chave] ?? 0}px">
        <button class="faz" onclick={(e) => onachado(a, origemDe(e))}>
          {#if a.feito}<span class="ok"><Icone nome="certo" /></span>{:else}<Gota t={20} />{/if}<span class="cresce"><b>{a.titulo}</b><small class="corta">{a.sub}</small></span>
        </button>
        {#if !a.feito}<button class="nao" aria-label="Deixar {a.texto} de lado" onclick={() => onignora(a)}><Icone nome="x" /></button>{/if}
      </div>
    {/each}
  </div>
  {#if barra}
    <div {id} class={['frases', { cima: barra.cima }]} role="listbox" aria-label="Frases" style:left="{barra.x}px" style:top="{barra.y}px">
      {#each achadas as f, i (f.atalho)}
        <button id="{id}-{i}" role="option" tabindex="-1" aria-selected={i === vez} onpointermove={(e) => andou(e) && (vez = i)} onpointerdown={(e) => { e.preventDefault(); usa(f); }}><b>/{f.atalho}</b><span class="corta">{f.texto}</span></button>
      {:else}<p class="apoio">Nenhuma frase com esse nome.</p>{/each}
    </div>
  {/if}
</div>

<style>
  /* A caixa toda é de escrever: tocar em qualquer ponto dela põe o cursor. */
  .grade {
    position: relative;
    flex: 1;
    display: grid;
    grid-template-rows: 1fr;
    container-type: inline-size;
  }
  .escrita {
    display: grid;
    min-height: 420px;
    transition: margin 0s;
  }
  .com .escrita {
    margin-right: 224px;
  }
  .espelho,
  textarea {
    grid-area: 1 / 1;
    width: 100%;
    margin: 0;
    padding: 0;
    border: 0;
    font: 400 17px/1.68 Inter, system-ui, sans-serif;
    letter-spacing: 0;
    white-space: pre-wrap;
    overflow-wrap: break-word;
    font-variant-ligatures: none;
  }
  .espelho {
    position: relative;
    pointer-events: none;
  }
  textarea {
    height: 100%;
    overflow: hidden;
    resize: none;
    background: none;
    color: transparent;
    caret-color: var(--tinta);
    outline: none;
  }
  textarea::selection {
    background: rgb(249 181 43 / 0.32);
  }
  /* A largura do título tem de ser a mesma no campo e no espelho: sombra engrossa sem mudar a letra. */
  .titulo {
    color: var(--link);
    -webkit-text-stroke: 0.45px var(--link);
  }
  .lacuna {
    border-radius: 6px;
    background: var(--atencao-suave);
    box-shadow: 0 0 0 3px var(--atencao-suave);
    color: var(--atencao);
  }
  .achado,
  .feito {
    text-decoration: underline 2px var(--ambar);
    text-underline-offset: 5px;
    text-decoration-skip-ink: none;
  }
  .espelho .feito {
    text-decoration-color: var(--feito);
  }
  .parcial {
    color: var(--tinta-3);
  }
  textarea::placeholder {
    color: var(--tinta-3);
    opacity: 1;
  }
  .fios {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
    pointer-events: none;
    fill: none;
    stroke: var(--ambar);
    stroke-width: 1.6;
  }
  .fios .feito {
    stroke: var(--feito);
  }
  .margem {
    position: absolute;
    right: -10px;
    top: 0;
    width: 210px;
  }
  .nota {
    position: absolute;
    left: 0;
    top: 0;
    width: 100%;
    display: flex;
    align-items: center;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: var(--papel);
    translate: 0 var(--y);
    transition: translate 280ms var(--curva), border-color 180ms;
    animation: chega 460ms var(--curva) backwards;
  }
  .nota:hover {
    border-color: var(--ambar);
  }
  .nota.feito {
    text-decoration: none;
    background: var(--feito-suave);
    border-color: var(--feito-suave);
  }
  @keyframes chega {
    from {
      opacity: 0;
      transform: translateX(-18px) scale(0.96);
    }
  }
  .faz {
    flex: 1;
    min-width: 0;
    min-height: 44px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 5px 4px 5px 11px;
    font-size: 13px;
    line-height: 1.3;
  }
  .faz small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .faz b {
    font-weight: 600;
  }
  .ok {
    color: var(--feito);
  }
  .nao {
    display: grid;
    place-items: center;
    align-self: stretch;
    width: 32px;
    min-height: var(--alvo);
    border-radius: var(--r);
    color: var(--tinta-3);
  }
  .nao:hover {
    background: var(--nevoa);
  }
  .frases {
    position: absolute;
    z-index: 5;
    width: 340px;
    max-width: 100%;
    max-height: 340px;
    overflow: auto;
    margin-top: 6px;
    padding: 8px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--papel);
    box-shadow: var(--sombra);
    transform-origin: 20px 0;
    animation: abre 220ms var(--curva);
  }
  .frases.cima {
    translate: 0 calc(-100% - 40px);
    transform-origin: 20px 100%;
  }
  @keyframes abre {
    from {
      opacity: 0;
      transform: scale(0.9);
    }
  }
  .frases button {
    display: grid;
    width: 100%;
    min-height: var(--alvo-g);
    align-content: center;
    padding: 6px 12px;
    border-radius: var(--r);
    font-size: 13px;
  }
  .frases b {
    font-weight: 600;
  }
  .frases span {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .frases [aria-selected='true'] {
    background: var(--suave);
  }
  .frases p {
    padding: 10px 12px;
  }
  /* É o espaço da folha que manda, não a tela: ao lado de outra parte ela é estreita mesmo no computador. */
  @container (max-width: 520px) {
    .com .escrita {
      margin-right: 0;
    }
    .margem {
      position: static;
      width: 100%;
      display: grid;
      gap: 8px;
      margin-top: 14px;
    }
    .nota {
      position: static;
      translate: none;
    }
  }
</style>
