<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import type { Ponto } from '../../../corpo/dados';
  import { uuid7 } from '../../../nucleo/id';
  import type { Marca } from '../../../nucleo/tipos';
  import Icone from '../../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../../pecas/lugar';
  import Pop from '../../../pecas/Pop.svelte';
  import Segmento from '../../../pecas/Segmento.svelte';
  import { ESPECIES } from '../../dados';
  import { ABERTO, Cena, FECHADO, type Camada, type NaCena, type Vista } from './cena';
  import { ehDor, fraseDoAchado, NO_CORPO, orgaoDe, orgaoPeloNome, ORGAOS, pontoDaRegiao, PONTOS, porteDe, regiaoDe, regioesDe, tem3d, type Achado, type Lado } from './dados';
  import Escore from './Escore.svelte';
  import { arruma, type Etiqueta } from './etiquetas';
  import PopAchado from './PopAchado.svelte';
  import Regua from './Regua.svelte';

  interface Props {
    especie: string;
    porte?: string | null;
    escore?: number | null;
    marcas: Marca[];
    leitura: boolean;
    onmarcas: (m: Marca[]) => void;
    onescore?: (n: number) => void;
  }
  const { especie, porte = null, escore = null, marcas, leitura, onmarcas, onescore }: Props = $props();

  const esp = $derived(tem3d(especie) ? especie : null);
  const achados = $derived(marcas as Achado[]);
  let casa = $state<HTMLDivElement>();
  let casaGrande = $state<HTMLDivElement>();
  let cena = $state.raw<Cena | null>(null);
  let pronto = $state(false);
  let sem3d = $state(false);
  let camada = $state<Camada>('corpo');
  let corte = $state(FECHADO);
  let falhou = $state('');
  let grande = $state<Origem | null>(null);
  let naLista = $state<Origem | null>(null);
  let qualLado = $state<{ regiao: string; de: Origem } | null>(null);
  let lado = $state<Lado>('direito');
  let pop = $state.raw<{ m: Achado; nova: boolean; de: Origem } | null>(null);
  let orgao = $state<string | null>(null);
  let ponto = $state<string | null>(null);
  let sobre = $state<{ nome: string; x: number; y: number } | null>(null);
  let etiquetas = $state.raw<Etiqueta[]>([]);
  let pega = $state.raw<{ x: number; y: number; dx: number; dy: number } | null>(null);
  let bolas = $state.raw<{ k: string; nome: string; x: number; y: number; frente: boolean }[]>([]);
  /** A nota enquanto a mão arrasta. Só vai para a ficha quando solta. */
  let viva = $state<number | null>(null);
  let porteVisto = $state<'p' | 'm' | 'g'>('m');

  const nota = $derived(viva ?? escore);
  const muda = $derived(!leitura && onescore !== undefined);
  const tamanho = $derived(porte ? porteDe(porte) : { p: -1, m: 0, g: 1 }[porteVisto]);
  const util = $derived(esp ? PONTOS[esp].find((p) => p.k === ponto) : undefined);
  const nomeEsp = $derived(ESPECIES.find((e) => e.v === especie)?.t.toLowerCase() ?? 'animal');

  const celular = (): boolean => innerWidth <= 760;
  const alta = (t: string): string => t.charAt(0).toUpperCase() + t.slice(1);
  /** Achado em órgão, ou na pele toda, não tem ponto no corpo. */
  const pontoDe = (m: Achado): Ponto | null => m.ponto ?? (esp ? pontoDaRegiao(esp, m.regiao, m.lado) : null);
  const vendo = $derived(pop ? [...achados.filter((m) => m.id !== pop!.m.id), pop.m] : achados);
  const naCena = $derived(vendo.flatMap((m): NaCena[] => { const p = pontoDe(m); return p ? [{ id: m.id, p, forca: ehDor(m) ? (m.forca ?? 0) : 3.5 }] : []; }));
  /** O que não cabe em etiqueta aparece escrito embaixo. */
  const fora = $derived(achados.filter((m) => sem3d || !esp || !pontoDe(m) || !etiquetas.some((e) => e.id === m.id)));

  onMount(() => {
    if (!esp) return;
    const c = new Cena(esp, {
      toque: (p, na) => toca(p, na),
      orgao: (k) => abreOrgao(k),
      sobre: (s) => (sobre = s && { nome: s.o ? (orgaoDe(s.o)?.nome ?? '') : nomeDoPonto(s.p!), x: s.x, y: s.y }),
      quadro,
    });
    if (!c.serve) {
      sem3d = true;
      return;
    }
    c.liga(nota ?? 5, tamanho).then(() => { pronto = true; }, () => (sem3d = true));
    cena = c;
    return () => c.solta();
  });
  $effect(() => {
    const onde = casaGrande ?? casa;
    if (onde && cena) cena.poeEm(onde);
  });
  $effect(() => {
    const l = naCena;
    if (pronto) cena?.marcas(l);
  });
  $effect(() => cena?.nota(nota ?? 5, untrack(() => arrasto !== null)));
  $effect(() => cena?.porte(tamanho));
  function nomeDoPonto(p: Ponto): string {
    const r = regiaoDe(esp!, p);
    return alta(r.regiao) + (r.lado ? `, lado ${r.lado}` : '');
  }

  async function troca(c: Camada): Promise<void> {
    camada = c;
    falhou = '';
    ponto = orgao = null;
    cena?.inteiro();
    try {
      await cena?.camada(c);
      if (camada === c) corte = c === 'orgaos' ? 0.3 : c === 'ossos' ? ABERTO : FECHADO;
    } catch {
      falhou = 'Esta parte não veio. Confira a internet e toque de novo.';
    }
  }
  function origemDoPonto(p: Ponto | null): Origem {
    const t = p && cena?.naTela(p);
    const r = cena?.tela.getBoundingClientRect();
    return t && r?.width ? { x: r.x + t.x - 40, y: r.y + t.y - 30, w: 80, h: 60 } : origemDe(casaGrande ?? casa);
  }
  function toca(p: Ponto, na: { x: number; y: number }): void {
    const ali = achados.find((m) => { const q = pontoDe(m); return q && Math.hypot(...q.map((v, i) => v - p[i]!)) < 0.035; });
    if (ali) return abreMarca(ali.id);
    if (!leitura) nova({ ...regiaoDe(esp!, p), ponto: p }, { x: na.x - 40, y: na.y - 30, w: 80, h: 60 });
  }
  function nova(onde: { regiao: string; lado: string | null; ponto?: Ponto | null }, de: Origem): void {
    const m: Achado = { id: uuid7(), regiao: onde.regiao, lado: onde.lado, tipo: null, forca: null, desde: null, nota: null };
    if (onde.ponto) m.ponto = onde.ponto.map((v) => Math.round(v * 1e4) / 1e4) as Ponto;
    pop = { m, nova: true, de };
    if (onde.ponto) cena?.mira(m.id, onde.ponto, undefined, undefined, celular());
  }
  export function abreMarca(id: string): void {
    const m = achados.find((x) => x.id === id);
    if (!m) return;
    const p = pontoDe(m);
    pop = { m: { ...m }, nova: false, de: origemDoPonto(p) };
    if (p) cena?.mira(id, p, undefined, undefined, celular());
  }
  /** Marca uma região pelo nome: da lista, ou de uma frase do texto. */
  export function novaEm(regiao: string, qual: string | null): void {
    const p = esp ? pontoDaRegiao(esp, regiao, qual) : null;
    nova({ regiao, lado: qual, ponto: p }, origemDoPonto(p));
  }
  export function escolheLado(regiao: string, de: Origem): void {
    qualLado = { regiao, de };
  }
  export function abreOrgao(k: string): void {
    void (async () => {
      if (camada !== 'orgaos') await troca('orgaos');
      if (falhou) return;
      orgao = orgao === k ? null : k;
      cena?.miraOrgao(orgao);
    })();
  }
  function fechaPop(): void {
    pop = null;
    cena?.inteiro();
  }
  function guarda(m: Achado): void {
    onmarcas((achados.some((x) => x.id === m.id) ? achados.map((x) => (x.id === m.id ? m : x)) : [m, ...achados]) as Marca[]);
  }
  function abrePonto(k: string): void {
    ponto = ponto === k ? null : k;
    if (util) cena?.mira(null, util.p, util.g, util.inc);
    else cena?.inteiro();
  }

  function quadro(): void {
    if (!cena || !esp) return;
    const w = cena.tela.clientWidth;
    const h = cena.tela.clientHeight;
    pega = muda && camada === 'corpo' && !pop && cena.inteiroAgora ? cena.pega() : null;
    bolas = camada === 'pontos' ? PONTOS[esp].map((p) => ({ k: p.k, nome: p.nome, ...(cena!.naTela(p.p) ?? { x: -99, y: 0, frente: false }) })) : [];
    const l = pop || orgao || camada === 'pontos' ? [] : achados.flatMap((m) => { const p = pontoDe(m); const t = p && cena!.naTela(p); return t ? [{ id: m.id, nome: alta(m.regiao), tipo: m.forca !== null && ehDor(m) ? `Dor ${m.forca}` : (m.tipo ?? ''), px: t.x, py: t.y, frente: t.frente }] : []; });
    if (l.length || etiquetas.length) etiquetas = arruma(l, w, h);
  }

  let arrasto = $state.raw<{ x: number; y: number; n: number; dx: number; dy: number } | null>(null);
  function puxa(e: PointerEvent): void {
    if (!arrasto) return;
    const v = arrasto.n + ((e.clientX - arrasto.x) * arrasto.dx + (e.clientY - arrasto.y) * arrasto.dy) / 13;
    viva = Math.max(1, Math.min(9, v));
  }
  function larga(e: PointerEvent): void {
    if (!arrasto) return;
    const n = Math.round(viva ?? arrasto.n);
    arrasto = null;
    if (e.type === 'pointerup') anota(n);
    else viva = null;
  }
  function anota(n: number): void {
    viva = null;
    if (n !== escore) onescore?.(n);
  }
  const vistas: { v: Vista; t: string; diz: string }[] = [{ v: 'esquerdo', t: 'Esquerdo', diz: 'Ver o lado esquerdo' }, { v: 'direito', t: 'Direito', diz: 'Ver o lado direito' }, { v: 'frente', t: 'Frente', diz: 'Ver de frente' }, { v: 'cima', t: 'De cima', diz: 'Ver de cima' }];
</script>

{#snippet escolha(depois: () => void)}
  <div class="pilha">
    <Segmento nome="Lado do animal" cheio opcoes={[{ v: 'direito', t: 'Lado direito' }, { v: 'esquerdo', t: 'Lado esquerdo' }]} valor={lado} onmuda={(v) => (lado = v)} />
    {#each regioesDe(especie) as g (g.grupo)}
      <div>
        <p class="miudo">{g.grupo}</p>
        <div class="fichas">
          {#each g.itens as r (r.nome)}
            {const l = $derived(r.temLado ? lado : null)}
            <button class="ficha" disabled={leitura} onpointerenter={() => esp && cena?.espia(pontoDaRegiao(esp, r.nome, l))} onpointerleave={() => cena?.espia(null)} onclick={() => { depois(); setTimeout(() => novaEm(r.nome, l), 150); }}>{alta(r.nome)}</button>
          {/each}
        </div>
      </div>
    {/each}
    <div class="fichas"><button class="ficha" disabled={leitura} onclick={() => { depois(); setTimeout(() => novaEm(NO_CORPO, null), 150); }}>{alta(NO_CORPO)}</button></div>
  </div>
{/snippet}
{#snippet escritos(l: Achado[])}
  {#if l.length}<ul class="escritos" aria-label="Achados">{#each l as m (m.id)}<li><button onclick={() => abreMarca(m.id)}>{fraseDoAchado(m)}</button></li>{/each}</ul>{/if}
{/snippet}
{#snippet regua()}
  {#if esp}<Escore {esp} {nota} {muda} desenho={!sem3d} onvive={(n) => (viva = n)} onpronto={anota} />{/if}
{/snippet}
{#snippet palco(g: boolean)}
  <Segmento nome="O que ver" cheio opcoes={[{ v: 'corpo', t: 'Corpo' }, { v: 'orgaos', t: 'Órgãos' }, { v: 'ossos', t: 'Ossos' }, { v: 'pontos', t: 'Pontos' }]} valor={camada} onmuda={troca} />
  {#if g}<div class="palco alto" bind:this={casaGrande}>{@render porCima()}</div>{:else}<div class="palco" bind:this={casa}>{#if !grande}{@render porCima()}{/if}</div>{/if}
  <div class="vistas">
    {#each vistas as v (v.v)}<button class="bt solto" aria-label={v.diz} onclick={() => { ponto = orgao = null; cena?.vista(v.v); }}>{v.t}</button>{/each}
    <span class="zoom"><button class="bt so" aria-label="Afastar" onclick={() => cena?.zoom(1.3)}><Icone nome="menos" /></button><button class="bt so" aria-label="Aproximar" onclick={() => cena?.zoom(1 / 1.3)}><Icone nome="mais" /></button></span>
  </div>
  {#if falhou}<p class="erro" role="alert">{falhou}</p>{/if}
{/snippet}
{#snippet porCima()}
  {#if !pronto}<p class="vindo apoio" role="status">Montando o animal</p>{/if}
  <svg class="fios" aria-hidden="true">{#each etiquetas as e (e.id)}<path d="M{e.x + e.w / 2} {e.y ? e.y : 34}L{e.px} {e.py}" stroke-dasharray={e.frente ? 'none' : '2 5'} />{#if e.frente}<circle cx={e.px} cy={e.py} r="2.5" />{/if}{/each}</svg>
  {#each etiquetas as e (e.id)}
    <button class="et" style:width="{e.w}px" style:transform="translate({e.x}px, {e.y}px)" onclick={() => abreMarca(e.id)}><b>{e.nome}</b><span>{e.tipo}</span></button>
  {/each}
  {#each bolas as b (b.k)}
    <button class={['bola', { sim: ponto === b.k, tras: !b.frente }]} title={b.nome} aria-label={b.nome} aria-pressed={ponto === b.k} style:transform="translate({b.x}px, {b.y}px)" onclick={() => abrePonto(b.k)}></button>
  {/each}
  {#if pega}
    <span class={['pega', { puxando: arrasto }]} aria-hidden="true" title="Arraste para mudar o escore" style:transform="translate({pega.x + pega.dx * 15}px, {pega.y + pega.dy * 15}px)" onpointerdown={(e) => { e.currentTarget.setPointerCapture(e.pointerId); arrasto = { x: e.clientX, y: e.clientY, n: nota ?? 5, dx: pega!.dx, dy: pega!.dy }; }} onpointermove={puxa} onpointerup={larga} onpointercancel={larga}>{nota === null ? '' : Math.round(nota)}</span>
  {/if}
  {#if sobre && !pop}<span class="dica" style:transform="translate({Math.min(sobre.x + 14, (cena?.tela.clientWidth ?? 300) - 190)}px, {Math.max(4, sobre.y - 36)}px)">{sobre.nome}</span>{/if}
{/snippet}
{#snippet painel()}
  {#if camada === 'corpo'}
    {@render escritos(fora)}
    {@render regua()}
    {#if especie === 'cao' && !porte}<div class="porte"><span class="miudo">Porte do desenho</span><Segmento nome="Porte do desenho" opcoes={[{ v: 'p', t: 'Pequeno' }, { v: 'm', t: 'Médio' }, { v: 'g', t: 'Grande' }]} valor={porteVisto} onmuda={(v) => (porteVisto = v)} /></div>{/if}
  {:else if camada === 'pontos'}
    <div class="fichas">{#each PONTOS[esp!] as p (p.k)}<button class={['ficha', { sim: ponto === p.k }]} aria-pressed={ponto === p.k} onclick={() => abrePonto(p.k)}>{p.curto}</button>{/each}</div>
    {#if util}
      <div class="util" role="status"><h3>{util.nome}</h3><p>{util.texto}</p><p class="miudo">Fonte: {#each util.fontes as f, i (f.url)}{i ? ' e ' : ''}<a href={f.url} target="_blank" rel="noreferrer">{f.t}</a>{/each}.</p></div>
    {:else}<p class="apoio">Toque num ponto para ver onde é e como se faz.</p>{/if}
  {:else}
    <div class="corte"><span>Corte</span><Regua nome="Corte, da cauda à cabeça" diz="{Math.round(((corte - FECHADO) / (ABERTO - FECHADO)) * 100)}% aberto" min={FECHADO} max={ABERTO} passo={0.01} valor={corte} onvive={(n) => { corte = n; cena?.corte(n); }} /></div>
    {#if camada === 'orgaos'}
      <div class="fichas">{#each ORGAOS as o (o.k)}<button class={['ficha', { sim: orgao === o.k }]} aria-pressed={orgao === o.k} onpointerenter={() => cena?.espia(null, o.k)} onpointerleave={() => cena?.espia(null)} onclick={() => abreOrgao(o.k)}><i style:background="rgb({o.cor.map((v) => Math.round(v * 235)).join(',')})"></i>{o.nome}</button>{/each}</div>
      {#if orgao && !leitura}<button class="bt" onclick={(e) => nova({ regiao: orgaoDe(orgao)!.nome.toLowerCase(), lado: null }, origemDe(e))}>Marcar achado: {orgaoDe(orgao)!.nome.toLowerCase()}</button>{/if}
      {@render escritos(achados.filter((m) => orgaoPeloNome(m.regiao)))}
    {/if}
    <p class="miudo"><b>Esquemático.</b> Forma, tamanho e lugar são aproximados. Serve para explicar, não para medir.</p>
  {/if}
{/snippet}

<section aria-label="No corpo">
  <header class="linha larga"><h2>No corpo</h2>{#if esp && !sem3d}<span class="linha"><button class="bt link" onclick={(e) => (naLista = origemDe(e))}>{leitura ? 'Ver a lista' : 'Escolher na lista'}</button><button class="bt link" onclick={(e) => (grande = origemDe(e))}>Ampliar</button></span>{/if}</header>
  {#if !esp || sem3d}
    <p class="apoio">{esp ? 'Este computador não abriu o 3D. Escolha aqui, vale do mesmo jeito.' : `Ainda não há desenho de ${nomeEsp}. Escolha o lugar pelo nome, o achado vale do mesmo jeito.`}</p>
    {@render escritos(achados)}
    {@render escolha(() => {})}
    {@render regua()}
  {:else}
    {@render palco(false)}
    {#if !grande}{@render painel()}{/if}
  {/if}
</section>

{#if grande}
  <Pop titulo="No corpo" sub={leitura ? '' : 'Toque no animal para marcar.'} tipo="centro" largura={1120} de={grande} onfecha={() => { grande = null; cena?.inteiro(); }}>
    {#snippet children()}<div class="grande"><div class="pilha">{@render palco(true)}</div><div class="lado">{@render painel()}</div></div>{/snippet}
  </Pop>
{/if}
{#if naLista}
  <Pop titulo="Escolher na lista" de={naLista} largura={420} onfecha={() => (naLista = null)}>
    {#snippet children(fecha)}{@render escolha(fecha)}{/snippet}
  </Pop>
{/if}
{#if qualLado}
  {const r = $derived(qualLado.regiao)}
  <Pop titulo="{alta(r)}: qual lado?" de={qualLado.de} largura={320} onfecha={() => (qualLado = null)}>
    {#snippet children(fecha)}
      <div class="fichas">{#each ['direito', 'esquerdo'] as l (l)}<button class="ficha" onclick={() => { const onde = r; fecha(); setTimeout(() => novaEm(onde, l), 150); }}>Lado {l}</button>{/each}</div>
    {/snippet}
  </Pop>
{/if}
{#if pop}
  <PopAchado m={pop.m} nova={pop.nova} de={pop.de} {leitura} par={['rins', 'pulmões'].includes(pop.m.regiao)} onmuda={(m) => (pop = { ...pop!, m })} onfecha={fechaPop} onguarda={guarda} ontira={(m) => onmarcas(marcas.filter((x) => x.id !== m.id))} />
{/if}

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    align-content: start;
  }
  h3 {
    font-size: 14px;
    font-weight: 600;
  }
  .palco {
    position: relative;
    height: 380px;
    overflow: hidden;
    border-radius: var(--r-g);
    background: var(--nevoa);
  }
  .alto {
    height: min(600px, calc(100dvh - 260px));
  }
  .vindo {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    animation: surge 300ms 500ms backwards;
  }
  .fios {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    fill: var(--tinta);
    stroke: var(--tinta-3);
    stroke-width: 1;
  }
  .fios circle {
    stroke: none;
  }
  .et {
    position: absolute;
    left: 0;
    top: 0;
    display: grid;
    align-content: center;
    min-height: 34px;
    padding: 4px 9px;
    border: 1px solid var(--linha);
    border-radius: var(--r-p);
    background: var(--papel);
    font-size: 12px;
    line-height: 1.25;
    text-align: left;
    color: var(--tinta-2);
  }
  .et b {
    font-weight: 600;
    color: var(--tinta);
  }
  .et > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bola {
    position: absolute;
    left: -8px;
    top: -8px;
    width: 16px;
    height: 16px;
    min-height: 0;
    padding: 0;
    border: 2px solid var(--tinta);
    border-radius: 50%;
    background: var(--papel);
  }
  .bola::after {
    content: '';
    position: absolute;
    inset: calc((12px - var(--alvo)) / 2);
  }
  .bola.sim {
    background: var(--cor);
  }
  .bola.tras:not(.sim) {
    opacity: 0.28;
  }
  .pega {
    position: absolute;
    left: -15px;
    top: -15px;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 14px;
    font-weight: 700;
    box-shadow: var(--sombra);
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .pega::after {
    content: '';
    position: absolute;
    inset: -7px;
  }
  .puxando {
    cursor: grabbing;
    box-shadow: 0 0 0 5px rgb(249 181 43 / 0.3);
  }
  .dica {
    position: absolute;
    left: 0;
    top: 0;
    padding: 5px 11px;
    border-radius: var(--r-p);
    background: var(--tinta);
    color: var(--papel);
    font-size: 12.5px;
    font-weight: 500;
    white-space: nowrap;
    pointer-events: none;
  }
  .vistas {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
  }
  .vistas .solto {
    padding-inline: 8px;
    font-size: 13px;
  }
  .zoom {
    display: flex;
    gap: 6px;
    margin-left: auto;
  }
  .fichas {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .miudo + .fichas {
    margin-top: 6px;
  }
  .ficha {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: var(--alvo);
    padding: 0 12px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    font-size: 13px;
    font-weight: 500;
  }
  .ficha:hover:not(:disabled),
  .ficha.sim {
    border-color: var(--cor);
    background: var(--suave);
  }
  .ficha i {
    width: 12px;
    height: 12px;
    border-radius: 50%;
  }
  .escritos {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
    border-block: 1px solid var(--linha);
  }
  .escritos li + li {
    border-top: 1px solid var(--linha);
  }
  .escritos button {
    width: 100%;
    min-height: var(--alvo);
    padding: 7px 2px;
    font-size: 13.5px;
    text-align: left;
  }
  .corte {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: 14px;
    font-size: 13px;
    font-weight: 500;
  }
  .util {
    display: grid;
    gap: 6px;
    font-size: 13.5px;
    line-height: 1.5;
  }
  a {
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .porte {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 10px;
  }
  .grande {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 28px;
  }
  .lado {
    display: grid;
    align-content: start;
    gap: 14px;
    max-height: calc(100dvh - 160px);
    overflow: auto;
  }
  @media (max-width: 760px) {
    .grande {
      grid-template-columns: minmax(0, 1fr);
    }
    .lado {
      max-height: none;
    }
    .alto {
      height: 48dvh;
    }
  }
  @media (max-width: 430px) {
    .palco:not(.alto) {
      height: 340px;
    }
    .vistas .solto {
      padding-inline: 5px;
    }
  }
</style>
