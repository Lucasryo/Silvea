<script lang="ts">
  import { onMount } from 'svelte';
  import { uuid7 } from '../nucleo/id';
  import type { Exame, Marca } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { Cena, type Camada, type MarcaNaCena } from './cena';
  import { corDaForca, doLado, ESTADOS, lugar, mesmoLugar, nomeDaMarca, orgaoDe, ORGAOS, REGIOES, regiaoEm, textoDaForca, type Ponto } from './dados';
  import { encosta, meio, type Malha } from './malha';
  import PopMarca from './PopMarca.svelte';
  import PopOrgao from './PopOrgao.svelte';

  interface Props {
    marcas: Marca[];
    exame: Exame;
    leitura?: boolean;
    onmarcas: (m: Marca[]) => void;
    onexame: (e: Exame) => void;
  }
  const { marcas, exame, leitura = false, onmarcas, onexame }: Props = $props();

  let casa = $state<HTMLDivElement>();
  let casaGrande = $state<HTMLDivElement>();
  let cena: Cena | null = null;
  let pele = $state.raw<Malha | null>(null);
  let sem3d = $state(false);
  let camada = $state<Camada>('corpo');
  let falhou = $state('');
  let perto = $state(false);
  let grande = $state<Origem | null>(null);
  let naLista = $state<Origem | null>(null);
  let qualLado = $state<{ regiao: string; de: Origem } | null>(null);
  let lado = $state<'direito' | 'esquerdo'>('direito');
  let aba = $state<'reg' | 'org'>('reg');
  type Aberto = { q: 'marca'; m: Marca; nova: boolean; de: Origem } | { q: 'orgao'; k: string; de: Origem };
  let pop = $state<Aberto | null>(null);
  let sobre = $state<{ nome: string; x: number; y: number } | null>(null);
  let etiquetas = $state.raw<{ id: string; nome: string; n: string; x: number; y: number; px: number; py: number; tras: boolean; cor: string; tom: string }[]>([]);

  /** Marca sem ponto guardado, como a que veio de uma frase, vai para o meio da região. */
  const pontos = new Map<string, Ponto>();
  function pontoDe(m: Marca): Ponto {
    if (m.ponto) return m.ponto;
    const k = `${m.regiao}|${m.lado}`;
    let p = pontos.get(k);
    if (!p && pele) {
      p = meio(pele, (q) => mesmoLugar(regiaoEm(q), m)) ?? meio(pele, (q) => regiaoEm(q).regiao === m.regiao) ?? [0, 1.1, 0.1];
      pontos.set(k, p);
    }
    return p ?? [0, 1.1, 0.1];
  }
  const vendo = $derived(pop?.q === 'marca' ? [...marcas.filter((m) => m.id !== (pop as { m: Marca }).m.id), pop.m] : marcas);

  onMount(() => {
    const c = (cena = new Cena({
      toque: (p, na) => toca(p, na),
      orgao: (k, na) => abreO(k, na.y),
      sobre: (s) => (sobre = s && { nome: s.o ? (orgaoDe(s.o)?.nome ?? '') : maiuscula(lugar(...s.p!)), x: s.x, y: s.y }),
      quadro: etiqueta,
    }));
    if (!c.serve) {
      sem3d = true;
      return;
    }
    c.liga((m) => {
      pele = m;
      return naCena();
    }).catch(() => (sem3d = true));
    return () => c.solta();
  });
  $effect(() => {
    const onde = casaGrande ?? casa;
    if (onde && cena) cena.poeEm(onde);
  });
  $effect(() => {
    if (pele && cena) cena.marcas(naCena());
  });
  const naCena = (): MarcaNaCena[] => vendo.map((m) => ({ id: m.id, p: pontoDe(m), forca: m.forca ?? 0 }));
  const maiuscula = (t: string): string => (t ? t[0]!.toUpperCase() + t.slice(1) : t);
  const celular = (): boolean => innerWidth <= 760;

  async function troca(c: Camada): Promise<void> {
    camada = c;
    falhou = '';
    aba = c === 'orgaos' ? 'org' : 'reg';
    try {
      await cena?.camada(c);
    } catch {
      falhou = 'Esta parte do corpo não veio. Confira a internet e toque de novo.';
    }
  }
  function origemDoPonto(p: Ponto): Origem {
    const t = cena?.naTela(p);
    const r = cena?.tela.getBoundingClientRect();
    return t && r ? { x: r.x + t.x - 40, y: r.y + t.y - 30, w: 80, h: 60 } : origemDe(casa);
  }
  /** O cartão fica ao lado do corpo inteiro, para não tapar o órgão que ele mostra. */
  function aoLadoDoCorpo(y: number): Origem {
    const r = (casaGrande ?? casa)!.getBoundingClientRect();
    return { x: r.x, y: Math.max(r.y, Math.min(y - 40, r.bottom - 80)), w: r.width, h: 80 };
  }
  function toca(p: Ponto, na: { x: number; y: number }): void {
    const perto = marcas.find((m) => Math.hypot(...pontoDe(m).map((v, i) => v - p[i]!)) < 0.05);
    if (perto) return abreMarca(perto.id);
    if (!leitura) nova(p, { x: na.x - 40, y: na.y - 30, w: 80, h: 60 });
  }
  function nova(p: Ponto, de: Origem): void {
    if (camada === 'orgaos') void troca('corpo');
    const m: Marca = { id: uuid7(), ...regiaoEm(p), tipo: null, forca: 4, desde: null, nota: null, ponto: p.map((v) => Math.round(v * 1e4) / 1e4) as Ponto };
    pop = { q: 'marca', m, nova: true, de };
    cena?.mira(m.id, p, celular());
  }
  export function abreMarca(id: string): void {
    const m = marcas.find((x) => x.id === id);
    if (!m) return;
    if (camada === 'orgaos') void troca('corpo');
    const p = pontoDe(m);
    pop = { q: 'marca', m: { ...m }, nova: false, de: origemDoPonto(p) };
    cena?.mira(id, p, celular());
  }
  /** Abre a marca de uma região dita no texto. */
  export function novaEm(regiao: string, qual: string | null): void {
    const v: Marca = { id: '', regiao, lado: qual, tipo: null, forca: 0, desde: null, nota: null };
    const p = pontoDe(v);
    nova(p, origemDoPonto(p));
  }
  /** O texto disse "joelho" e não disse qual: mostra os dois lados, e a pessoa escolhe. */
  export function escolheLado(regiao: string, de: Origem): void {
    qualLado = { regiao, de };
  }
  export function abreOrgao(k: string): void {
    void abreO(k);
  }
  async function abreO(k: string, y = innerHeight / 2): Promise<void> {
    if (camada !== 'orgaos') await troca('orgaos');
    if (falhou) return;
    pop = { q: 'orgao', k, de: aoLadoDoCorpo(y) };
    cena?.miraOrgao(k, celular());
  }
  function fechaPop(): void {
    pop = null;
    cena?.inteiro();
  }

  /** Etiquetas na margem, ligadas ao ponto por um fio, sem uma cobrir a outra. */
  function etiqueta(): void {
    perto = cena?.perto ?? false;
    if (!cena || pop) return void (etiquetas.length && (etiquetas = []));
    const w = cena.tela.clientWidth;
    const h = cena.tela.clientHeight;
    const itens =
      camada === 'orgaos'
        ? Object.entries(exame).slice(0, 5).flatMap(([k, x]) => {
            const o = orgaoDe(k);
            return o ? [{ id: k, nome: x.t[0] ? `${o.nome}: ${x.t[0].toLowerCase()}` : o.nome, n: '', p: cena!.centro(k), cor: `var(--${ESTADOS[x.e].tom})`, tom: `var(--${ESTADOS[x.e].tom})` }] : [];
          })
        : [...marcas].sort((a, b) => (b.forca ?? 0) - (a.forca ?? 0)).slice(0, 5).map((m) => ({ id: m.id, nome: nomeDaMarca(m), n: String(m.forca), p: pontoDe(m), cor: corDaForca(m.forca), tom: textoDaForca(m.forca) }));
    const r: typeof etiquetas = [];
    const postos = itens.map((i) => ({ i, t: cena!.naTela(i.p) })).filter((x): x is { i: (typeof itens)[number]; t: { x: number; y: number; z: number } } => x.t !== null);
    for (const esq of [true, false]) {
      let y0 = 8;
      for (const { i, t } of postos.filter((x) => x.t.x < w / 2 === esq).sort((a, b) => a.t.y - b.t.y)) {
        const y = Math.max(y0, Math.min(t.y - 22, h - 110));
        y0 = y + 52;
        r.push({ ...i, x: esq ? 0 : w, y, px: t.x, py: t.y, tras: t.z < -0.03 });
      }
    }
    etiquetas = r;
  }
  function espia(p: Ponto | null, o: string | null = null): void {
    cena?.espia(p, o);
  }
  const vistas: [string, number][] = [['Frente', 0], ['Costas', Math.PI], ['Lado', Math.PI / 2]];
</script>

{#snippet escolha(depois: () => void)}
  <div class="pilha">
    <Segmento nome="Escolher por" cheio opcoes={[{ v: 'reg', t: 'Regiões' }, { v: 'org', t: 'Órgãos' }]} valor={aba} onmuda={(v) => { aba = v; void troca(v === 'org' ? 'orgaos' : 'corpo'); }} />
    {#if aba === 'reg'}
      <Segmento nome="Lado do corpo" cheio opcoes={[{ v: 'direito', t: 'Lado direito' }, { v: 'esquerdo', t: 'Lado esquerdo' }]} valor={lado} onmuda={(v) => (lado = v)} />
      {#each REGIOES as g (g.grupo)}
        <div>
          <p class="miudo">{g.grupo}</p>
          <div class="fichas">
            {#each g.itens as r (r.nome)}
              {const p = $derived(doLado(r, lado))}
              <button class="ficha" disabled={leitura} onpointerenter={() => espia(p)} onpointerleave={() => espia(null)} onclick={() => { const q = pele ? encosta(pele, p) : p; depois(); setTimeout(() => nova(q, sem3d ? origemDe(casa) : origemDoPonto(q)), 150); }}>{r.nome}</button>
            {/each}
          </div>
        </div>
      {/each}
    {:else}
      <div class="fichas">
        {#each ORGAOS as o (o.k)}
          {const x = $derived(exame[o.k])}
          <button class="ficha" onpointerenter={() => espia(null, o.k)} onpointerleave={() => espia(null)} onclick={() => { depois(); setTimeout(() => void abreO(o.k), 150); }}><i style:background="rgb({o.cor.map((v) => Math.round(v * 235)).join(',')})"></i>{o.nome}{#if x}<b style:color="var(--{ESTADOS[x.e].tom})">{x.t[0] ?? ESTADOS[x.e].nome}</b>{/if}</button>
        {/each}
      </div>
    {/if}
  </div>
{/snippet}

{#snippet controles()}
  <div class="vistas">
    {#each vistas as [nome, g] (nome)}<button class="bt" aria-label="Ver {nome.toLowerCase()}" onclick={() => cena?.vira(g)}>{nome}</button>{/each}
    <button class="bt so" aria-label="Afastar" onclick={() => cena?.zoom(1.3)}><Icone nome="menos" /></button>
    <button class="bt so" aria-label="Aproximar" onclick={() => cena?.zoom(1 / 1.3)}><Icone nome="mais" /></button>
    {#if !grande}<button class="bt so" aria-label="Abrir em grande" onclick={(e) => (grande = origemDe(e))}><Icone nome="amplia" /></button>{/if}
  </div>
{/snippet}
{#snippet credito()}
  <p class="credito">Modelo: <a href="https://lifesciencedb.jp/bp3d/" target="_blank" rel="noreferrer">BodyParts3D</a>, © DBCLS, <a href="https://creativecommons.org/licenses/by-sa/2.1/jp/deed.pt" target="_blank" rel="noreferrer">CC BY-SA 2.1 JP</a></p>
{/snippet}
{#snippet camadas()}
  <Segmento nome="Camada do corpo" cheio opcoes={[{ v: 'corpo', t: 'Corpo' }, { v: 'orgaos', t: 'Órgãos' }, { v: 'vasos', t: 'Vasos' }, { v: 'ossos', t: 'Ossos' }]} valor={camada} onmuda={troca} />
{/snippet}

<section aria-label="Onde dói">
  <header class="linha larga"><h2>Onde dói</h2><button class="bt link" onclick={(e) => (naLista = origemDe(e))}>{leitura ? 'Ver a lista' : 'Escolher na lista'}</button></header>
  {#if sem3d}
    <div class="sem"><p class="apoio">Este computador não abriu o 3D. Escolha aqui, vale do mesmo jeito.</p>{@render escolha(() => {})}</div>
  {:else}
    {@render camadas()}
    <div class={['palco', { perto }]} bind:this={casa}>
      {#if !pele}<p class="vindo apoio" role="status">Montando o corpo</p>{/if}
      {#if !grande}
        <svg class="fios" aria-hidden="true">{#each etiquetas as e (e.id)}<path d="M{e.x ? e.x - 118 : 118} {e.y + 22}C{(e.px + (e.x ? e.x - 118 : 118)) / 2} {e.y + 22} {(e.px + (e.x ? e.x - 118 : 118)) / 2} {e.py} {e.px} {e.py}" stroke={e.cor} stroke-dasharray={e.tras ? '2 6' : 'none'} />{/each}</svg>
        {#each etiquetas as e (e.id)}
          <button class={['et', { dir: e.x }]} style:transform="translateY({e.y}px)" onclick={() => (camada === 'orgaos' ? abreOrgao(e.id) : abreMarca(e.id))}>{#if e.n}<b style:color={e.tom}>{e.n}</b>{/if}<span>{e.nome}</span></button>
        {/each}
      {/if}
      {#if sobre && !pop && !grande}<span class="dica" style:transform="translate({Math.min(sobre.x + 14, 200)}px, {Math.max(4, sobre.y - 36)}px)">{sobre.nome}</span>{/if}
      {#if !grande}{@render controles()}{/if}
    </div>
    {#if falhou}<p class="erro" role="alert">{falhou}</p>{/if}
    {@render credito()}
  {/if}
</section>

{#if grande}
  <Pop titulo="Onde dói" sub={leitura ? '' : 'Toque no corpo para marcar.'} tipo="centro" largura={1080} de={grande} onfecha={() => { grande = null; cena?.inteiro(); }}>
    {#snippet children()}
      <div class="grande">
        <div class="lado">{@render escolha(() => {})}</div>
        <div>
          {@render camadas()}
          <div class={['palco alto', { perto }]} bind:this={casaGrande}>
            {#if sobre && !pop}<span class="dica" style:transform="translate({sobre.x + 14}px, {Math.max(4, sobre.y - 36)}px)">{sobre.nome}</span>{/if}
            {@render controles()}
          </div>
          {@render credito()}
        </div>
      </div>
    {/snippet}
  </Pop>
{/if}
{#if naLista}
  <Pop titulo="Escolher na lista" de={naLista} largura={420} onfecha={() => (naLista = null)}>
    {#snippet children(fecha)}{@render escolha(fecha)}{/snippet}
  </Pop>
{/if}
{#if qualLado}
  {const r = $derived(qualLado.regiao)}
  <Pop titulo="{r[0]!.toUpperCase()}{r.slice(1)}: qual lado?" de={qualLado.de} largura={320} onfecha={() => (qualLado = null)}>
    {#snippet children(fecha)}
      <div class="fichas">
        {#each ['direito', 'esquerdo'] as l (l)}<button class="ficha" onclick={() => { const onde = r; fecha(); setTimeout(() => novaEm(onde, l), 150); }}>Lado {l}</button>{/each}
      </div>
    {/snippet}
  </Pop>
{/if}
{#if pop?.q === 'marca'}
  <PopMarca
    bind:m={pop.m}
    nova={pop.nova}
    de={pop.de}
    {leitura}
    onfecha={fechaPop}
    onguarda={(m) => onmarcas(marcas.some((x) => x.id === m.id) ? marcas.map((x) => (x.id === m.id ? m : x)) : [m, ...marcas])}
    ontira={(m) => onmarcas(marcas.filter((x) => x.id !== m.id))}
  />
{:else if pop?.q === 'orgao'}
  <PopOrgao k={pop.k} de={pop.de} {leitura} atual={exame[pop.k]} onfecha={fechaPop} onmuda={(k, x) => { const { [k]: _, ...resto } = exame; onexame(x ? { ...resto, [k]: x } : resto); }} />
{/if}

<style>
  section {
    display: grid;
    gap: 10px;
    align-content: start;
  }
  .palco {
    position: relative;
    height: 516px;
    overflow: hidden;
    border-radius: var(--r-g);
  }
  .palco::before {
    content: '';
    position: absolute;
    left: 14%;
    right: 14%;
    bottom: 46px;
    height: 34px;
    border-radius: 50%;
    background: radial-gradient(closest-side, rgb(20 20 22 / 0.13), transparent);
    pointer-events: none;
    transition: opacity 220ms;
  }
  .perto::before {
    opacity: 0;
  }
  .alto {
    height: min(620px, calc(100dvh - 300px));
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
    fill: none;
    stroke-width: 1.4;
  }
  .et {
    position: absolute;
    left: 0;
    top: 0;
    display: flex;
    align-items: center;
    gap: 7px;
    max-width: 118px;
    min-height: var(--alvo);
    padding: 5px 11px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    background: color-mix(in srgb, var(--papel) 94%, transparent);
    font-size: 12.5px;
    font-weight: 600;
    line-height: 1.2;
  }
  .dir {
    left: auto;
    right: 0;
  }
  .et b {
    font-size: 15px;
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
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    display: flex;
    justify-content: center;
    gap: 6px;
  }
  .vistas .bt {
    padding-inline: 12px;
    font-size: 13px;
  }
  .vistas .so {
    padding: 0;
  }
  .credito {
    font-size: 11.5px;
    text-align: center;
    color: var(--tinta-3);
  }
  .credito a {
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .fichas {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 6px;
  }
  .ficha {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: var(--alvo);
    padding: 0 14px;
    border: 1px solid var(--linha-forte);
    border-radius: 999px;
    font-size: 13px;
    font-weight: 500;
  }
  .ficha:hover:not(:disabled) {
    border-color: var(--cor);
    background: var(--suave);
  }
  .ficha i {
    width: 14px;
    height: 14px;
    border-radius: 50%;
  }
  .ficha b {
    font-size: 12px;
    font-weight: 600;
  }
  .sem {
    display: grid;
    gap: 14px;
    padding: 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .grande {
    display: grid;
    grid-template-columns: 340px minmax(0, 1fr);
    gap: 28px;
  }
  .lado {
    max-height: calc(100dvh - 200px);
    overflow: auto;
    padding-right: 6px;
  }
  @media (max-width: 480px) {
    .vistas {
      gap: 4px;
    }
    .vistas .bt:not(.so) {
      padding-inline: 8px;
    }
  }
  @media (max-width: 760px) {
    .grande {
      grid-template-columns: 1fr;
    }
    .grande > :last-child {
      order: -1;
    }
    .alto {
      height: 56dvh;
    }
  }
</style>
