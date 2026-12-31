<script lang="ts">
  import { onMount } from 'svelte';
  import { busca as comBusca, le, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { diaCurto, horaDe, partes } from '../nucleo/tempo';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { codigoDe, comSegundo, exporta, FACETAS, filtroDe, lugar, milhar, NIVEIS, PERIODOS, quando, type Faceta, type NivelRegistro, type Periodo, type Registro, type Registros } from './console';
  import { FUSO } from './dados';
  import { tempoDe } from './sistema';

  /**
   * O que passou pelo servidor e merece ser lido. O filtro mora no endereço da página, então dá para mandar a alguém.
   * Ao vivo, o que chega entra por cima. Arrastar no gráfico escolhe a hora; tocar numa linha abre ela ali mesmo.
   */
  const { qual }: { qual: string | null } = $props();
  const f = $derived(filtroDe(qual));
  const NOMES: Record<Faceta, string> = { rota: 'Caminho', clinica: 'Clínica', codigo: 'Motivo', servidor: 'Servidor', versao: 'Versão', aparelho: 'Aparelho' };
  let r = $state.raw<Registros | null>(null);
  let itens = $state.raw<Registro[]>([]);
  let novos = $state.raw<Set<string>>(new Set());
  let erro = $state('');
  let indo = $state(false);
  let vivo = $state(false);
  let aberto = $state<string | null>(null);
  let texto = $state('');
  let pop = $state.raw<{ q: Faceta; de: Origem } | null>(null);
  let procura = $state('');
  let pedido = 0;
  const ZERO = '00000000-0000-0000-0000-000000000000';
  /** O último que se viu. Na lista vazia, o começo do período: sem marca, o servidor refaria o gráfico e as opções a cada volta. */
  let topo: string | null = null;
  const periodo = $derived((f.periodo as Periodo) ?? '24h');
  const niveis = $derived(new Set((f.nivel?.split(',') ?? []) as NivelRegistro[]));
  const recorte = $derived(!!f.de);
  const vai = (m: Record<string, string | null>): void => void (location.hash = lugar('registros', { ...f, ...m }));

  async function busca(mais = false): Promise<void> {
    const n = ++pedido;
    indo = true;
    try {
      const v = await le<Registros>(`/plataforma/registros${comBusca({ ...f, ...(mais && { cursor: r?.cursor }) })}`);
      if (n !== pedido) return;
      if (mais) [itens, r] = [[...itens, ...v.itens], { ...r!, cursor: v.cursor }];
      else [r, itens, topo, novos] = [v, v.itens, v.topo ?? (v.de ? `${v.de}_${ZERO}` : null), new Set()];
      erro = '';
    } catch (e) {
      if (n === pedido) erro = recado(e);
    }
    if (n === pedido) indo = false;
  }
  $effect(() => {
    void qual;
    texto = f.busca ?? '';
    void busca();
  });
  let espera: ReturnType<typeof setTimeout>;
  $effect(() => {
    const t = texto.trim();
    clearTimeout(espera);
    if (t !== (f.busca ?? '')) espera = setTimeout(() => vai({ busca: t || null }), 350);
    return () => clearTimeout(espera);
  });
  /** Só o que chegou desde a última vez. Se a pessoa está lendo uma linha, a lista cresce sem tirar ela do lugar. */
  async function ouve(): Promise<void> {
    if (document.hidden || indo) return;
    const n = pedido;
    try {
      const v = await le<Registros>(`/plataforma/registros${comBusca({ ...f, ...(topo ? { depois: topo } : {}) })}`);
      if (n !== pedido || !v.itens.length) return;
      topo = v.topo ?? topo;
      novos = new Set(v.itens.map((i) => i.id));
      itens = [...v.itens, ...itens].slice(0, 400);
    } catch {
      /* a próxima volta tenta de novo */
    }
  }
  $effect(() => {
    if (!vivo) return;
    const t = setInterval(ouve, 2500);
    return () => clearInterval(t);
  });
  onMount(() => () => clearTimeout(espera));

  // O gráfico: sessenta pedaços empilhados do mais grave ao mais quieto, e um arrasto que recorta a hora.
  const N = $derived(r?.pedacos ?? 60);
  const pilhas = $derived.by(() => {
    const p = Array.from({ length: N }, () => ({}) as Partial<Record<NivelRegistro, number>>);
    for (const x of r?.pilhas ?? []) p[x.i]![x.nivel] = x.n;
    return p;
  });
  const somaDe = (p: Partial<Record<NivelRegistro, number>>): number => Object.values(p).reduce((a, b) => a + b, 0);
  const pico = $derived(Math.max(1, ...pilhas.map(somaDe)));
  const contas = $derived(Object.fromEntries(NIVEIS.map((n) => [n.v, pilhas.reduce((t, p) => t + (p[n.v] ?? 0), 0)])) as Record<NivelRegistro, number>);
  const blocos = $derived(pilhas.flatMap((p, i) => {
    let y = 100;
    return [...NIVEIS].reverse().filter((n) => p[n.v]).map((n) => { const h = (p[n.v]! / pico) * 100; y -= h; return { i, y, h, v: n.v }; });
  }));
  const [ini, fim] = $derived([Date.parse(r?.de ?? ''), Date.parse(r?.ate ?? '')]);
  const horaEm = (i: number): number => ini + ((fim - ini) * i) / N;
  const diz = (t: number): string => (fim - ini > 90_000_000 ? `${diaCurto(partes(t, FUSO).dia)}, ${horaDe(t, FUSO)}` : horaDe(t, FUSO));
  let caixa = $state<HTMLDivElement>();
  let pega = $state<{ a: number; b: number } | null>(null);
  let em = $state<number | null>(null);
  const onde = (e: PointerEvent): number => { const q = caixa!.getBoundingClientRect(); return Math.max(0, Math.min(N - 1, Math.floor(((e.clientX - q.x) / q.width) * N))); };
  const corta = (a: number, b: number): void => vai({ de: new Date(horaEm(Math.min(a, b))).toISOString(), ate: new Date(horaEm(Math.max(a, b) + 1)).toISOString(), periodo: null });
  function solta(): void {
    if (pega) corta(pega.a, pega.b);
    pega = null;
  }
  function anda(e: KeyboardEvent): void {
    if (e.key === 'Enter' && em !== null) return corta(em, em);
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    em = Math.max(0, Math.min(N - 1, (em ?? N) + d));
  }
  const liga = (n: NivelRegistro): void => {
    const s = new Set(niveis);
    if (!s.delete(n)) s.add(n);
    vai({ nivel: [...s].join(',') || null });
  };
  const ativas = $derived(FACETAS.filter((k) => f[k]));
  const nomeDa = (k: Faceta): string => r?.opcoes?.[k].find((o) => o.v === f[k])?.t ?? f[k] ?? '';
  const opcoes = $derived(pop ? (r?.opcoes?.[pop.q] ?? []).filter((o) => o.t.toLowerCase().includes(procura.trim().toLowerCase())) : []);
  const copia = (t: string, disse: string): Promise<void> => navigator.clipboard.writeText(t).then(() => avisos.mostra(disse), () => avisos.ruim('O navegador não deixou copiar.'));
  async function leva(): Promise<void> {
    try {
      await exporta('registros', f);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
  const um = (n: NivelRegistro): string => NIVEIS.find((x) => x.v === n)!.um;
</script>

<Faixa>
  <Acha nome="Procurar nos registros" dica="Código ou caminho" bind:valor={texto} />
  <button class={['bt vivo', { sim: vivo }]} aria-pressed={vivo} disabled={recorte} onclick={() => ((vivo = !vivo), vivo && void ouve())}><i></i>{vivo ? 'Ao vivo' : 'Ver ao vivo'}</button>
  <span class="cresce"></span>
  <Segmento nome="Período" opcoes={PERIODOS} valor={recorte ? ('' as Periodo) : periodo} onmuda={(x) => vai({ periodo: x, de: null, ate: null })} />
  <button class="bt" onclick={leva}>Baixar planilha</button>
</Faixa>
<div class="pagina-p tudo">
  <section aria-label="Quando aconteceu">
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div bind:this={caixa} class="tempo" role="img" tabindex="0" aria-label="Registros no tempo. Setas andam, Enter escolhe a hora." onpointermove={(e) => { em = onde(e); if (pega) pega = { ...pega, b: em }; }} onpointerdown={(e) => { const i = onde(e); pega = { a: i, b: i }; caixa?.setPointerCapture(e.pointerId); }} onpointerup={solta} onpointercancel={() => (pega = null)} onpointerleave={() => !pega && (em = null)} onblur={() => (em = null)} onkeydown={anda}>
      <svg viewBox="0 0 {N} 100" preserveAspectRatio="none" aria-hidden="true">{#each blocos as b (`${b.i}${b.v}`)}<rect class={b.v} x={b.i + 0.08} y={b.y} width="0.84" height={b.h} />{/each}</svg>
      {#if pega}<span class="corte" style:left="{(Math.min(pega.a, pega.b) / N) * 100}%" style:width="{((Math.abs(pega.a - pega.b) + 1) / N) * 100}%"></span>{/if}
      {#if em !== null && r}{const p = $derived(pilhas[em]!)}<span class="fio" style:left="{((em + 0.5) / N) * 100}%"></span>
        <div class={['conta', { volta: em > N * 0.6 }]} style:left="{((em + 0.5) / N) * 100}%"><b>{diz(horaEm(em))} às {diz(horaEm(em + 1))}</b>{#each NIVEIS.filter((n) => p[n.v]) as n (n.v)}<span><i class={n.v}></i>{n.t}<b>{p[n.v]}</b></span>{:else}<span>Nada aqui</span>{/each}</div>{/if}
    </div>
    <div class="horas" aria-hidden="true">{#if r}<span>{diz(ini)}</span><span>{diz((ini + fim) / 2)}</span><span>{recorte ? diz(fim) : 'agora'}</span>{/if}</div>
  </section>

  <div class="linha quebra filtros">
    {#each NIVEIS as n (n.v)}<button class="pilula nivel" aria-pressed={niveis.has(n.v)} onclick={() => liga(n.v)}><i class={n.v}></i>{n.t}<b>{milhar(contas[n.v])}</b></button>{/each}
    <span class="risca" aria-hidden="true"></span>
    {#each FACETAS.filter((k) => k !== 'aparelho' && !f[k] && r?.opcoes?.[k].length) as k (k)}<button class="pilula" onclick={(e) => ((procura = ''), (pop = { q: k, de: origemDe(e) }))}>{NOMES[k]}</button>{/each}
    {#each ativas as k (k)}<button class="pilula tira" aria-pressed="true" aria-label="Tirar {NOMES[k]} {nomeDa(k)}" onclick={() => vai({ [k]: null })}>{nomeDa(k)}<span aria-hidden="true">×</span></button>{/each}
    {#if f.erro}<button class="pilula tira" aria-pressed="true" onclick={() => vai({ erro: null })}>Só um erro<span aria-hidden="true">×</span></button>{/if}
    {#if recorte}<button class="pilula tira" aria-pressed="true" onclick={() => vai({ de: null, ate: null })}>{diz(ini)} às {diz(fim)}<span aria-hidden="true">×</span></button>{/if}
    {#if ativas.length + niveis.size + (f.erro ? 1 : 0) + (recorte ? 1 : 0) > 1}<button class="bt link" onclick={() => (location.hash = 'registros')}>Limpar tudo</button>{/if}
  </div>

  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
  {#if !r}{#if !erro}<Osso n={10} alto={36} />{/if}
  {:else if !itens.length}<Vazio titulo={f.busca ? `Nada com "${f.busca}"` : 'Nada neste período'} texto={vivo ? 'Quando algo acontecer, aparece aqui sozinho.' : 'Tente um período maior ou tire um filtro. O registro fica guardado por 14 dias.'} />
  {:else}<ol class="lista" aria-label="Registros" aria-live={vivo ? 'polite' : 'off'}>
      {#each itens as i (i.id)}
        <li class={{ novo: novos.has(i.id), aberto: aberto === i.id }}>
          <button class="reg" aria-expanded={aberto === i.id} onclick={() => (aberto = aberto === i.id ? null : i.id)}><i class={i.nivel} title={um(i.nivel)}></i><time>{periodo === '7d' || periodo === '30d' ? quando(i.em) : comSegundo(i.em)}</time><span class="st">{i.status || um(i.nivel)}</span><span class="rota corta"><small>{i.metodo === 'TELA' ? 'Tela' : i.metodo}</small> {i.rota}{#if i.texto}<em>{i.texto}</em>{/if}</span><span class="casa corta">{i.clinica?.nome ?? ''}</span><span class={['ms', { ruim: i.ms >= 1600 }]}>{i.metodo === 'TELA' ? '' : tempoDe(i.ms)}</span></button>
          {#if aberto === i.id}<div class="dentro sobe">
              {#if i.texto}<p class="fala">{i.texto}</p>{/if}
              <dl>
                <div><dt>Código na tela da pessoa</dt><dd><button class="trecho" onclick={() => copia(codigoDe(i.id), 'Código copiado.')}>{codigoDe(i.id)}</button></dd></div>
                <div><dt>Quando</dt><dd>{quando(i.em)}, {comSegundo(i.em).slice(-2)} s</dd></div>
                <div><dt>Caminho</dt><dd><button class="trecho" onclick={() => vai({ rota: `${i.metodo} ${i.rota}` })}>{i.metodo} {i.rota}</button></dd></div>
                {#if i.clinica}<div><dt>Clínica</dt><dd><button class="trecho" onclick={() => vai({ clinica: i.clinica!.id })}>{i.clinica.nome}</button></dd></div>{/if}
                {#if i.codigo}<div><dt>Motivo</dt><dd><button class="trecho" onclick={() => vai({ codigo: i.codigo })}>{i.codigo}</button></dd></div>{/if}
                <div><dt>Servidor</dt><dd>{i.servidor}, versão {i.versao.slice(0, 12)}</dd></div>
                {#if i.aparelho}<div><dt>Aparelho</dt><dd>{i.aparelho}</dd></div>{/if}
                {#if i.origem}<div><dt>Rede</dt><dd>{i.origem}</dd></div>{/if}
              </dl>
              <div class="linha quebra">{#if i.erro_id}<a class="bt" href="#erros/{i.erro_id}">Abrir o erro</a>{/if}{#if i.clinica}<a class="bt solto" href="#clinicas/{i.clinica.id}">Abrir a clínica</a>{/if}<button class="bt solto" onclick={() => corta(Math.max(0, Math.floor(((Date.parse(i.em) - ini) / (fim - ini)) * N)), Math.max(0, Math.floor(((Date.parse(i.em) - ini) / (fim - ini)) * N)))}>Ver o que houve em volta</button></div>
            </div>{/if}
        </li>
      {/each}
    </ol>
    {#if r.cursor}<button class="bt mais" disabled={indo} onclick={() => busca(true)}>Ver mais cedo</button>{/if}
    <p class="miudo">Fica escrito tudo o que falhou, foi recusado ou demorou, e um em cada cinquenta dos normais. Nenhum traz paciente nem diz quem da clínica pediu.</p>{/if}
</div>
{#if pop}{const k = $derived(pop!.q)}<Pop titulo={NOMES[k]} de={pop.de} largura={340} onfecha={() => (pop = null)}>{#snippet children(fecha)}
  {#if (r?.opcoes?.[k].length ?? 0) > 8}<input class="entrada" type="search" placeholder="Procurar" aria-label="Procurar {NOMES[k]}" data-foco bind:value={procura} />{/if}
  <ul class="opcoes">{#each opcoes as o (o.v)}<li><button onclick={() => { vai({ [k]: o.v }); fecha(); }}><span class="corta">{o.t}</span><b>{milhar(o.n)}</b></button></li>{:else}<li class="apoio">Nada com esse nome.</li>{/each}</ul>
{/snippet}</Pop>{/if}

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
  }
  .vivo i {
    width: 9px;
    height: 9px;
    border-radius: 0 50% 50%;
    background: var(--linha-forte);
    rotate: 45deg;
  }
  .vivo.sim i {
    background: var(--cor);
    animation: pinga 1.4s ease-in-out infinite;
  }
  @keyframes pinga {
    50% {
      scale: 1.5;
    }
  }
  .tempo {
    position: relative;
    height: 104px;
    border-bottom: 1px solid var(--linha-forte);
    cursor: crosshair;
    touch-action: pan-y;
    user-select: none;
  }
  .tempo svg {
    width: 100%;
    height: 100%;
  }
  /* Do mais grave ao mais quieto: só os dois primeiros têm cor. */
  rect.erro {
    fill: var(--critico);
  }
  rect.lotado {
    fill: var(--atencao);
  }
  rect.recusado {
    fill: #45474b;
  }
  rect.lento {
    fill: #85878b;
  }
  rect.aviso {
    fill: #b9babb;
  }
  rect.normal {
    fill: #dcdcd9;
  }
  i {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 2px;
    background: #dcdcd9;
  }
  i.erro {
    background: var(--critico);
  }
  i.lotado {
    background: var(--atencao);
  }
  i.recusado {
    background: #45474b;
  }
  i.lento {
    background: #85878b;
  }
  i.aviso {
    background: #b9babb;
  }
  .corte {
    position: absolute;
    inset-block: 0;
    background: rgb(249 181 43 / 0.28);
    box-shadow: inset 1.5px 0 var(--cor), inset -1.5px 0 var(--cor);
  }
  .fio {
    position: absolute;
    inset-block: 0;
    width: 1px;
    background: var(--tinta);
    pointer-events: none;
  }
  .conta {
    position: absolute;
    z-index: 4;
    top: 8px;
    display: grid;
    gap: 3px;
    width: max-content;
    margin-left: 10px;
    padding: 10px 12px;
    border-radius: var(--r);
    background: #fff;
    box-shadow: var(--sombra);
    font-size: 13px;
    pointer-events: none;
  }
  .conta span {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .conta span b {
    margin-left: auto;
    padding-left: 14px;
  }
  .volta {
    margin-left: -10px;
    translate: -100% 0;
  }
  .horas {
    display: flex;
    justify-content: space-between;
    padding-top: 4px;
    color: var(--tinta-3);
    font-size: 12px;
  }
  b {
    font-weight: 600;
  }
  .filtros {
    gap: 7px;
  }
  .pilula {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    max-width: 320px;
  }
  .nivel b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  .tira span {
    font-size: 16px;
    line-height: 1;
  }
  .risca {
    width: 1px;
    height: 20px;
    margin: 0 5px;
    background: var(--linha-forte);
  }
  .lista {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
  }
  .lista li + li {
    border-top: 1px solid var(--linha);
  }
  .novo {
    animation: chega 1.6s ease-out;
  }
  @keyframes chega {
    from {
      background: var(--suave);
    }
    30% {
      background: var(--suave);
    }
  }
  .reg {
    display: grid;
    grid-template-columns: 8px auto 62px minmax(0, 1fr) minmax(0, 170px) 62px;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: var(--alvo);
    padding: 4px 14px;
    font-size: 13px;
  }
  .reg:hover {
    background: var(--nevoa);
  }
  .reg:focus-visible {
    outline-offset: -2px;
  }
  time,
  .casa,
  .rota small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  time {
    min-width: 58px;
  }
  .st {
    font-weight: 600;
  }
  .rota small {
    display: inline-block;
    min-width: 50px;
  }
  em {
    margin-left: 12px;
    color: var(--tinta-2);
    font-style: normal;
  }
  .ms {
    text-align: right;
  }
  .ruim {
    color: var(--atencao);
    font-weight: 600;
  }
  .aberto {
    background: var(--nevoa);
  }
  .dentro {
    padding: 6px 16px 16px 34px;
  }
  .fala {
    margin-bottom: 10px;
    font-size: 15px;
    font-weight: 550;
    overflow-wrap: anywhere;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 10px 20px;
    margin-bottom: 14px;
  }
  dt {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  dd {
    overflow-wrap: anywhere;
  }
  .opcoes {
    display: grid;
    margin: 6px -8px 0;
  }
  .opcoes button {
    display: flex;
    gap: 12px;
    width: 100%;
    min-height: var(--alvo);
    align-items: center;
    padding: 4px 8px;
    border-radius: var(--r-p);
  }
  .opcoes button:hover {
    background: var(--nevoa);
  }
  .opcoes span {
    flex: 1;
  }
  .opcoes b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  .miudo {
    max-width: 78ch;
  }
  @media (max-width: 760px) {
    .reg {
      grid-template-columns: 8px minmax(0, 1fr) auto;
      grid-template-areas: 'n r m' '. c t';
      gap: 1px 10px;
      padding: 8px 12px;
    }
    .reg i {
      grid-area: n;
    }
    .reg time {
      grid-area: t;
      text-align: right;
    }
    .st {
      display: none;
    }
    .rota {
      grid-area: r;
    }
    .rota small {
      min-width: 0;
    }
    .casa {
      grid-area: c;
    }
    .ms {
      grid-area: m;
    }
    .dentro {
      padding-left: 30px;
    }
    .filtros {
      flex-wrap: nowrap;
      overflow-x: auto;
      margin-inline: -16px;
      padding: 2px 16px;
    }
    .filtros > * {
      flex: none;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .vivo.sim i,
    .novo {
      animation: none;
    }
  }
</style>
