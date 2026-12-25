<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Icone from '../../../pecas/Icone.svelte';
  import Segmento from '../../../pecas/Segmento.svelte';
  import { escreve } from '../../numero';
  import { Cena, type Etiqueta, type Vista } from './cena';
  import { idade as idadeEm, imc, type Achado, type Medidas } from './conta';
  import type { Corpo } from './forma';
  import Lista from './Lista.svelte';
  import { MEDIDAS, type Medida } from './malha';
  import { busca } from './modelo';
  import { achaTodas, emTexto, ESTIMADO, mudou, NOMES, paradasDe, referencia } from './paradas';
  import { fotografa, type Quadro } from './quadro';
  import Regua from './Regua.svelte';
  import Tempo from './Tempo.svelte';

  /**
   * O corpo com as medidas da consulta. O que a fita mediu manda na forma; o resto sai do peso e aparece tracejado, como estimado.
   * `guarda` identifica a pessoa para lembrar, neste navegador, de quem prefere não se ver.
   */
  interface Props {
    pessoa: { nascimento: string | null; sexo: string | null };
    agora: Record<string, number | null>;
    antes: { em: string; valores: Record<string, number> }[];
    meta?: { peso?: number } | null;
    onfoca?: (campo: string) => void;
    foco?: string | null;
    guarda?: string;
    hoje?: string;
    gestante?: boolean;
  }
  const { pessoa, agora, antes, meta = null, onfoca, foco = null, guarda = '', hoje = new Date().toLocaleDateString('en-CA'), gestante = false }: Props = $props();

  // Quem prefere não se ver.
  const chave = $derived(`silvea.corpo.sem.${guarda}`);
  const lembra = (): boolean => { try { return localStorage.getItem(chave) === '1'; } catch { return false; } };
  let sem = $state(lembra());
  function troca(v: boolean): void {
    sem = v;
    try { if (v) localStorage.setItem(chave, '1'); else localStorage.removeItem(chave); } catch { /* navegador sem memória: vale só agora */ }
  }
  const anos = $derived(idadeEm(pessoa.nascimento, hoje));
  const porque = $derived(
    gestante ? 'Na gestação a tela mostra só os números: este desenho não acompanha a barriga da gravidez.'
    : anos === null ? 'Sem a data de nascimento na ficha, a tela mostra só os números. O desenho é só de adulto.'
    : anos < 18 ? 'Antes dos 18 anos a tela mostra só os números. O corpo ainda está crescendo, e este desenho é de adulto.' : '');
  const mostra = $derived(!porque && !sem);

  const paradas = $derived(paradasDe(antes, agora as Medidas, meta, hoje));
  const deHoje = $derived(paradas.findIndex((p) => p.tipo === 'agora'));
  /** Enquanto ninguém mexe no tempo, a tela acompanha o que está sendo digitado. */
  let solto = $state<number | null>(null);
  const onde = $derived(Math.min(solto ?? deHoje, paradas.length - 1));
  const vez = $derived(Math.round(onde));
  const p = $derived(paradas[vez]!);
  let vista = $state<Vista>('um');
  let contra = $state<string | null>(null);
  const ir = $derived(referencia(paradas, vez, contra));
  const ref = $derived(ir >= 0 ? paradas[ir]! : null);
  const compara = $derived(vista !== 'um' && ref !== null);
  let grande = $state(false);
  let numeros = $state(true);

  // O corpo de cada parada, feito só quando alguém olha para ele.
  let corpo = $state.raw<Corpo | null>(null);
  let falhou = $state(false);
  let cena = $state.raw<Cena | null>(null);
  let casa = $state<HTMLDivElement>();
  let raiz: HTMLElement;
  let tempo = $state<Tempo>();
  let etiquetas = $state.raw<Etiqueta[]>([]);
  let centros = $state.raw<[number, number]>([0, 0]);
  let margem = $state(8);
  const guardados = new Map<string, { v: string; r: Achado }>();
  const achados = $derived(corpo && mostra ? achaTodas(corpo, paradas, pessoa, guardados) : []);
  /** Os braços param no mesmo lugar em todas as datas: na comparação só muda o que é do corpo. */
  const bracos = $derived(Math.floor(Math.min(0.5, ...achados.map((a) => a.bracos)) * 25) / 25);
  const fotos = new WeakMap<Achado, { bracos: number; q: Quadro }>();
  function foto(i: number): Quadro | null {
    const a = achados[i];
    if (!a || !corpo) return null;
    let f = fotos.get(a);
    if (f?.bracos !== bracos) fotos.set(a, (f = { bracos, q: fotografa(corpo, a.estado, bracos) }));
    return f.q;
  }
  const q = $derived(mostra && corpo ? foto(vez) : null);
  const qref = $derived(mostra && corpo && ir >= 0 ? foto(ir) : null);

  function carrega(): void {
    falhou = false;
    busca().then((c) => (corpo = c), () => (falhou = true));
  }
  $effect(() => { if (mostra && !corpo) carrega(); });
  $effect(() => {
    if (!mostra || !corpo || !casa) return;
    const c = new Cena(corpo.m, { anel: (k) => toca(k), quadro: () => { etiquetas = c.etiquetas(); centros = c.centros(); const w = c.tela.clientWidth; margem = Math.max(8, w / 2 - c.beira - 146); } }, location.search.includes('sem3d'));
    cena = c;
    c.poeEm(casa);
    return () => { c.solta(); cena = null; };
  });
  $effect(() => {
    if (!cena || !achados.length) return;
    const [i, t] = [Math.floor(onde), onde % 1];
    if (t > 0.001) cena.mostra(0, foto(i + 1)!, foto(i)!, t);
    else cena.mostra(0, foto(i)!);
  });
  /** Antes da primeira medida de hoje o corpo ainda é o da última vez: não há contorno para mostrar. */
  const igual = $derived(!['peso', 'altura', ...MEDIDAS].some((k) => p.v[k as Medida]));
  $effect(() => { if (cena) { if (qref && !(igual && vista === 'um')) cena.mostra(1, qref); else cena.some(); } });
  $effect(() => cena?.vista(vista));
  $effect(() => cena?.aneis(Object.fromEntries(MEDIDAS.map((k) => [k, Boolean(p.v[k])])) as Record<Medida, boolean>));
  const focado = $derived(MEDIDAS.find((k) => k === foco) ?? null);
  $effect(() => cena?.foca(focado));
  const fala = $derived(emTexto(p));
  $effect(() => cena?.tela.setAttribute('aria-label', `Corpo em 3D. ${fala} Setas giram.`));

  function toca(k: Medida): void {
    if (grande) return void cena?.foca(k);
    if (solto !== null) tempo?.vai(deHoje);
    onfoca?.(k);
  }
  async function amplia(v: boolean): Promise<void> {
    grande = v;
    await tick();
    // Fica por cima de tudo sem sair do lugar na página: o corpo e a digitação continuam como estavam.
    if (v) {
      raiz.setAttribute('popover', 'manual');
      raiz.showPopover?.();
      document.documentElement.requestFullscreen?.().catch(() => {});
      raiz.querySelector<HTMLElement>('[data-sai]')?.focus();
    } else {
      raiz.hidePopover?.();
      raiz.removeAttribute('popover');
      if (document.fullscreenElement) void document.exitFullscreen().catch(() => {});
      raiz.querySelector<HTMLElement>('[data-amplia]')?.focus();
    }
  }
  onMount(() => {
    const saiu = (): void => { if (!document.fullscreenElement && grande) void amplia(false); };
    document.addEventListener('fullscreenchange', saiu);
    return () => document.removeEventListener('fullscreenchange', saiu);
  });
  /** Em tela cheia o Tab não sai do que está à vista, e Esc volta. */
  function tecla(e: KeyboardEvent): void {
    if (!grande) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      void amplia(false);
    } else if (e.key === 'Tab') {
      const l = [...raiz.querySelectorAll<HTMLElement>('button:not([tabindex="-1"]), input, select, canvas')].filter((x) => x.offsetParent !== null || x === document.activeElement);
      const [a, b] = [l[0], l.at(-1)];
      if (e.shiftKey && document.activeElement === a) { e.preventDefault(); b?.focus(); }
      else if (!e.shiftKey && document.activeElement === b) { e.preventDefault(); a?.focus(); }
    }
  }
  /** Duas de cada lado, com lugar para o dedo entre uma e outra. */
  const postas = $derived.by(() => {
    const r: (Etiqueta & { t: number })[] = [];
    for (const l of [-1, 1] as const) {
      let y = 0;
      for (const e of etiquetas.filter((x) => x.lado === l).sort((a, b) => a.y - b.y)) {
        const t = Math.max(y, e.y - 28);
        y = t + 63;
        r.push({ ...e, t });
      }
    }
    return r;
  });
  const vistas: [string, number][] = [['Frente', 0], ['Lado', Math.PI / 2], ['Costas', Math.PI]];
  const alturaDe = (i: number): number | null => paradas[i]?.v.altura ?? null;
  const imcDe = (i: number): number | null => (paradas[i] ? imc(paradas[i].tipo === 'meta' ? { ...paradas[i].v, altura: alturaDe(deHoje) ?? paradas.findLast((x) => x.v.altura)?.v.altura ?? null } : paradas[i].v) : null);
  const falta = $derived(!p.v.peso && !p.v.altura ? 'espera o peso e a altura' : !p.v.peso ? 'espera o peso' : 'espera a altura');
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section bind:this={raiz} class={['corpo', { grande }]} aria-label="Corpo com as medidas" onkeydown={tecla}>
  <header>
    {#if mostra && ref}<Segmento nome="Como ver" opcoes={[{ v: 'um', t: 'Um corpo' }, { v: 'cima', t: 'Por cima' }, { v: 'lado', t: 'Lado a lado' }]} valor={vista} onmuda={(v) => (vista = v)} />{/if}
    <span class="acoes">
      {#if grande}<button type="button" class="bt solto" onclick={() => (numeros = !numeros)}>{numeros ? 'Esconder os números' : 'Mostrar os números'}</button>{/if}
      {#if !porque}<button type="button" class="bt solto" aria-pressed={sem} onclick={() => troca(!sem)}>{sem ? 'Mostrar o corpo' : 'Sem o corpo'}</button>{/if}
      {#if grande}<button type="button" class="bt" data-sai onclick={() => amplia(false)}>Voltar</button>
      {:else if mostra}<button type="button" class="bt so" data-amplia aria-label="Tela cheia, para mostrar à pessoa" title="Tela cheia, para mostrar à pessoa" onclick={() => amplia(true)}><Icone nome="amplia" /></button>{/if}
    </span>
  </header>

  <div class="miolo">
    {#if mostra}
      <div class="palco" bind:this={casa}>
        {#if falhou}<p class="vindo">O corpo não veio. <button type="button" class="bt link" onclick={carrega}>Tentar de novo</button></p>
        {:else if !corpo}<p class="vindo apoio" role="status">Montando o corpo</p>{/if}
        {#if corpo && !falhou && compara && vista === 'lado'}
          {#each [[ref!, centros[0]], [p, centros[1]]] as const as [x, c] (x.id)}<span class="data" style:left="{c}px">{x.nome}</span>{/each}
        {:else if corpo && !falhou && numeros}
          <svg class="fios" aria-hidden="true">{#each postas as e (e.k)}{const x0 = $derived(e.lado < 0 ? margem + 90 : (casa?.clientWidth ?? 0) - margem - 90)}<path class={{ luz: focado === e.k }} d="M{x0} {e.t + 24}L{e.x} {e.y}" stroke-dasharray={p.v[e.k] ? undefined : '3 4'} />{/each}</svg>
          {#each postas as e (e.k)}
            {const v = $derived(p.v[e.k])}
            {const m = $derived(ref ? mudou(v, ref.v[e.k]) : '')}
            <button type="button" class={['et', { dir: e.lado > 0, luz: focado === e.k, est: !v }]} style:--m="{margem}px" style:transform="translateY({e.t}px)" aria-label="{NOMES[e.k]}: {v ? `${escreve(v, 1)} cm` : `${ESTIMADO[e.k]} pelo desenho`}. Ir para o campo" onclick={() => toca(e.k)}>
              <span>{NOMES[e.k]}</span>
              {#if v}<b>{escreve(v, 1)}<small>cm</small></b>{:else}<em>{ESTIMADO[e.k]}</em>{/if}
              {#if m}<i>{m}{ref!.tipo === 'agora' ? (m === 'igual' ? ' a hoje' : ' que hoje') : contra ? ` ${ref!.curto}` : ''}</i>{:else if !v && ref?.v[e.k] && p.tipo === 'agora'}<i>era {escreve(ref.v[e.k], 1)}</i>{/if}
            </button>
          {/each}
        {/if}
        {#if corpo && !falhou}<div class="vistas">{#each vistas as [nome, g] (nome)}<button type="button" class="bt" aria-label="Ver {nome === 'Lado' ? 'de lado' : nome === 'Frente' ? 'de frente' : 'de costas'}" onclick={() => cena?.vira(g)}>{nome}</button>{/each}</div>{/if}
      </div>
    {:else if porque}<p class="porque">{porque}</p>{/if}

    <div class="ao-lado">
      {#if paradas.length > 1}<Tempo bind:this={tempo} {paradas} valor={onde} contra={ir} {fala} onmuda={(v) => (solto = v === deHoje ? null : v)} />{/if}
      {#if compara && mostra && paradas.length > 2}
        <label class="com">Comparar com <select class="entrada" value={ref!.id} onchange={(e) => (contra = e.currentTarget.value)}>{#each paradas as x, i (x.id)}{#if i !== vez}<option value={x.id}>{x.nome}</option>{/if}{/each}</select></label>
      {/if}
      {#if numeros || !grande}<Regua v={imcDe(vez)} antes={ref ? imcDe(ir) : null} nome={p.tipo === 'agora' ? '' : p.nome.toLowerCase()} de={ref?.tipo === 'agora' ? 'hoje' : 'era'} idade={anos} {falta} />{/if}
      <div class={{ 'so-leitor': mostra && !compara && !grande }} hidden={grande && !numeros}><Lista {p} {ref} q={compara || grande ? q : null} qref={compara || grande ? qref : null} altura={!compara || grande} />{#if compara && mostra}<p class="nota pe">Visto de cima, o tamanho da volta é o medido e a forma é do desenho.</p>{/if}</div>
      {#if mostra && !grande && !compara}<p class="nota">{#if MEDIDAS.some((k) => !p.v[k])}Linha cheia é medida. Tracejada é estimada pelo peso.{:else}O desenho segue as medidas. Não é uma foto da pessoa.{/if}</p>{/if}
      {#if mostra && achados[vez]?.limite.length}<p class="nota">O desenho não chega na medida de {achados[vez]!.limite.map((k) => NOMES[k].toLowerCase()).join(' e ')}. Vale o número digitado.</p>{/if}
    </div>
  </div>
  <p class="so-leitor" aria-live="polite">{mostra && solto !== null && onde % 1 === 0 ? fala : ''}</p>
</section>

<style>
  .corpo {
    display: grid;
    gap: 10px;
    align-content: start;
    width: auto;
    margin: 0;
    padding: 0;
    border: 0;
    background: var(--papel);
    color: inherit;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .acoes {
    display: flex;
    gap: 4px;
    margin-left: auto;
  }
  .miolo,
  .ao-lado {
    display: grid;
    gap: 14px;
    align-content: start;
    min-width: 0;
  }
  .palco {
    position: relative;
    /* O corpo inteiro aparece sem rolar a consulta. */
    height: clamp(400px, 100dvh - 480px, 560px);
    overflow: hidden;
    border-radius: var(--r-g);
    background: linear-gradient(var(--feito-suave), var(--nevoa) 70%, var(--feito-suave));
  }
  .vindo {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    text-align: center;
  }
  .fios {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    fill: none;
  }
  path {
    stroke: var(--tinta-3);
    stroke-width: 1;
  }
  path.luz {
    stroke: var(--cor-funda);
    stroke-width: 2;
  }
  .et {
    position: absolute;
    left: var(--m);
    top: 0;
    display: grid;
    width: 90px;
    min-height: 48px;
    align-content: center;
    padding: 4px 9px;
    border: 1px solid transparent;
    border-radius: var(--r);
    background: color-mix(in srgb, var(--papel) 90%, transparent);
    box-shadow: var(--sombra-p);
    line-height: 1.2;
    transition: border-color 160ms;
  }
  .et:hover {
    border-color: var(--linha-forte);
  }
  .dir {
    left: auto;
    right: var(--m);
  }
  .et.luz {
    border-color: var(--cor);
    background: var(--suave);
  }
  .est {
    border: 1px dashed var(--linha-forte);
    box-shadow: none;
  }
  .et span {
    color: var(--tinta-2);
    font-size: 12px;
  }
  .et b {
    font-size: 16px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }
  .et b small {
    margin-left: 3px;
    color: var(--tinta-3);
    font-size: 11.5px;
    font-weight: 400;
    letter-spacing: 0;
  }
  .et em,
  .et i {
    color: var(--tinta-3);
    font-size: 12px;
    font-style: normal;
  }
  .et i {
    color: var(--tinta-2);
  }
  .data {
    position: absolute;
    top: 12px;
    transform: translateX(-50%);
    font-size: 13px;
    font-weight: 600;
  }
  .vistas {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 8px;
    display: flex;
    justify-content: center;
    gap: 5px;
    pointer-events: none;
  }
  .vistas .bt {
    padding-inline: 11px;
    font-size: 13px;
    pointer-events: auto;
  }
  .com {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .com select {
    width: auto;
  }
  .porque {
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--bandeja);
    color: var(--tinta-2);
  }
  .nota {
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .pe {
    margin-top: 8px;
  }
  .grande {
    position: fixed;
    inset: 0;
    z-index: 90;
    grid-template-rows: auto minmax(0, 1fr);
    width: 100vw;
    height: 100dvh;
    max-width: none;
    max-height: none;
    padding: 16px 24px 24px;
    overflow: auto;
  }
  .grande .miolo {
    grid-template-columns: minmax(0, 1fr) minmax(300px, 380px);
    gap: 28px;
    align-content: stretch;
  }
  .grande .palco {
    height: 100%;
    min-height: 420px;
  }
  .grande .ao-lado {
    gap: 24px;
    align-content: center;
  }
  @media (max-width: 760px) {
    .palco {
      height: 430px;
    }
    .grande {
      padding: 10px 14px 18px;
    }
    .grande .miolo {
      grid-template-columns: minmax(0, 1fr);
      align-content: start;
      gap: 16px;
    }
    .grande .palco {
      height: 62dvh;
    }
  }
</style>
