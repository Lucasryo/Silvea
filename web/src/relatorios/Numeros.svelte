<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { ia } from '../ia/pede.svelte';
  import { busca } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCheio } from '../nucleo/tempo';
  import { agenda } from '../agenda/estado.svelte';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import AltoDoPapel from '../pecas/novas/AltoDoPapel.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Equipe from './Equipe.svelte';
  import { dizMesDaMargem, mesDaMargem, modelos as osModelos, pegaRelatorio, type MesDaMargem } from './fechado';
  import { antesDe, cabeca, compara, dizAntes, dizPeriodo, filtraveis, mostra, noPeriodo, periodo, periodoDoEndereco, recorta, vazias, vitrine } from './leitura';
  import DaReceita from '../recibos/DaReceita.svelte';
  import Partes from './Partes.svelte';
  import PopEscolhe from './PopEscolhe.svelte';
  import PopFiltro from './PopFiltro.svelte';
  import PopLeva from './PopLeva.svelte';
  import PopPeriodo from './PopPeriodo.svelte';
  import TabelaViva from './Tabela.svelte';
  import type { Periodo } from './tipos';

  /** Um relatório aberto: o número, a tabela que o explica e o filtro. O endereço guarda qual, quando e de quem. */
  const { id }: { id: string } = $props();
  const posto = $derived(periodoDoEndereco(rota.parametros));
  /** Sem período escolhido, a margem abre no último mês com repasse fechado: no mês corrente ainda não há sobra. */
  let mes = $state.raw<MesDaMargem | null>(null);
  const sozinha = $derived(id === 'margem' && !posto);
  const p = $derived<Periodo>(posto ?? (sozinha ? (mes ?? periodo('passado', sessao.hoje)) : periodo('mes', sessao.hoje)));
  const noventa = $derived(periodo('noventa', sessao.hoje));
  const quem = $derived(rota.parametros.get('quem') ?? '');
  const lista = new Fonte(osModelos);
  const modelos = $derived(lista.dado?.itens ?? []);
  const m = $derived(modelos.find((x) => x.id === id));
  const chama = (x: Periodo, mais: Record<string, string> = {}): string => `/relatorios/${id}${busca({ ...x, profissional_id: m?.por_profissional ? quem : '', ...mais })}`;
  const f = new Fonte(async () => (m ? await pegaRelatorio(m.id, chama(p)) : null));
  /** O mesmo pedaço de antes chega depois, sem segurar a tela. Se falhar, a tela só não compara. */
  const a = new Fonte(async () => (m ? { id: m.id, p: antesDe(p), r: await pegaRelatorio(m.id, chama(antesDe(p))) } : null));
  onMount(() => {
    void lista.busca();
    if (sessao.tem('ia_numeros')) ia.busca().catch(() => {});
    return vigia(['caixa', 'producao', 'orcamento', 'opiniao', 'estoque'], () => m && void f.busca());
  });
  let texto = $state('');
  let so = $state.raw<Record<number, string[]>>({});
  let limpo = '';
  $effect(() => {
    void [p.de, p.ate, quem];
    if (!m) return;
    if (sozinha && !mes) return void mesDaMargem(sessao.hoje).then((x) => (mes = x));
    // O filtro vale para as colunas deste relatório: trocou, começa de novo.
    if (limpo !== m.id) [limpo, texto, so] = [m.id, '', {}];
    void f.busca().then(() => a.busca());
  });
  const r = $derived(f.dado && f.dado.id === id ? f.dado : null);
  const t = $derived(r && recorta(r, texto, so));
  const filtrado = $derived(Boolean(r && t !== r));
  const filtros = $derived(r ? filtraveis(r) : []);
  const fora = $derived(r ? vazias(r) : []);
  const antes = $derived(a.dado && r && a.dado.id === r.id && a.dado.p.de === antesDe({ de: r.de, ate: r.ate }).de ? a.dado : null);
  const v = $derived(r && t && t.linhas.length ? vitrine(r.id, t) : null);
  const inteiro = $derived(r && v && filtrado && r.id !== 'margem' ? mostra(v.tipo, v.i < 0 ? r.linhas.length : (r.total?.[v.i] ?? null)) : '');
  const deAntes = $derived(r && antes?.r.linhas.length ? vitrine(r.id, antes.r) : null);
  const muda = $derived(v && !filtrado ? compara(v, deAntes) : '');
  const vai = (outro: string, x: Periodo | null, k: string): void => rota.vai(`/relatorios/${outro}${busca({ de: x?.de, ate: x?.ate, quem: k })}`, true);
  const nomeDe = $derived(m?.por_profissional ? agenda.profissionais.find((x) => x.id === quem)?.nome : undefined);
  const dizFiltro = $derived([...filtros.filter((x) => so[x.i]?.length).map((x) => `${x.nome}: ${so[x.i]!.join(', ')}`), ...(texto.trim() ? [`com "${texto.trim()}"`] : [])].join('. '));
  function semFiltro(): void {
    texto = '';
    so = {};
  }
  /** O PDF leva o relatório inteiro. Com filtro, sai a folha da tela, só com o que ficou nela. */
  async function imprime(de: Origem): Promise<void> {
    if (!filtrado) return void (pop = { q: 'papel', de });
    await tick();
    print();
  }
  type Aberto = { q: 'qual' | 'quando' | 'leva' | 'como' | 'pergunta' | 'papel'; de: Origem } | { q: 'filtro'; i: number; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  const abre = (x: 'qual' | 'quando' | 'leva' | 'como' | 'pergunta') => (e: MouseEvent): void => void (pop = { q: x, de: origemDe(e) });
  const some = (x: Aberto): void => void (pop === x && (pop = null));
</script>

<Faixa>
  <Partes />
  <span class="cresce"></span>
  {#if sessao.tem('ia_numeros') && ia.pronta}<button class="bt" aria-label="Perguntar" onclick={abre('pergunta')}><Gota t={17} /><span class="longo">Perguntar</span></button>{/if}
  {#if m?.por_profissional}<Equipe {quem} onmuda={(k) => vai(id, posto, k)} />{/if}
  <button class="bt" aria-label="Período: {dizPeriodo(p, sessao.hoje)}. Mudar" onclick={abre('quando')}>{alta(dizPeriodo(p, sessao.hoje))}<Icone nome="baixo" /></button>
  <button class="bt tinta" disabled={!t?.linhas.length} onclick={abre('leva')}>Levar</button>
</Faixa>

<div class={['pagina', { deitada: (r?.colunas.length ?? 0) - fora.length > 7 }]}>
  {#if m}
    <div class="so-papel"><AltoDoPapel titulo={m.nome} sub="De {diaCheio(p.de)} a {diaCheio(p.ate)}{nomeDe ? `, só ${nomeDe}` : ''}" /></div>
    <header class="nome">
      <a class="bt so solto sem-papel" aria-label="Todos os relatórios" href="/relatorios/lista{posto ? busca({ ...posto }) : ''}" {@attach liga}><Icone nome="esq" /></a>
      <h2 class="sem-papel"><button class="dedo" onclick={abre('qual')}>{m.nome}<Icone nome="baixo" /></button><small>{sozinha && mes ? dizMesDaMargem(mes) : m.diz}</small></h2>
      {#if v}
        <p class="fato"><strong>{mostra(v.tipo, v.valor)}</strong><small>{v.nome}{muda && antes ? `, ${muda} ${dizAntes(antes.p)}` : inteiro ? `, de ${inteiro}` : ''}</small></p>
      {/if}
    </header>

    {#if m.id === 'receita_saude'}<div class="receita sem-papel"><DaReceita /></div>{/if}
    {#if r && t}
      {#if r.linhas.length}
        <div class="controle sem-papel">
          <div class="acha"><Acha nome="Procurar nas linhas" dica="Procurar nas linhas" bind:valor={texto} /></div>
          {#each filtros as x (x.i)}{const n = $derived(so[x.i]?.length ?? 0)}<button class={['bt', { ligado: n }]} aria-label="Filtrar por {x.nome}{n ? `, ${n} escolhidos` : ''}" onclick={(e) => (pop = { q: 'filtro', i: x.i, de: origemDe(e) })}>{n === 1 ? so[x.i]![0] : x.nome}{#if n > 1}<b class="n">{n}</b>{/if}<Icone nome="baixo" /></button>{/each}
          {#if filtrado}<button class="bt solto" onclick={semFiltro}>Limpar</button>{/if}
          <span class="cresce"></span>
          {#if r.definicoes.length}<button class="bt solto" onclick={abre('como')}>Como contamos</button>{/if}
        </div>
        <div class={['corpo', { indo: f.indo }]}>
          {#if r.id === 'margem' && t.linhas.length}{#await import('./Margem.svelte') then { default: Margem }}<Margem {t} p={{ de: r.de, ate: r.ate }} />{/await}{/if}
          {#if t.linhas.length}{#key r.id}<TabelaViva {t} {fora} antes={filtrado ? null : (antes?.r ?? null)} />{/key}
          {:else}<Vazio titulo="Nenhuma linha com esse filtro" texto="O período tem {r.linhas.length}. Tire o filtro para ver todas."><button class="bt" onclick={semFiltro}>Tirar o filtro</button></Vazio>{/if}
          <p class="pe miudo">
            <span>{filtrado ? `${t.linhas.length} de ` : ''}{r.linhas.length} {r.linhas.length === 1 ? 'linha' : 'linhas'}</span>
            {#if fora.length}<span>Sem dado ainda: {fora.map((i) => cabeca(r.colunas[i]!).toLowerCase()).join(', ')}.</span>{/if}
            {#if r.cortada}<span class="corte">Só as primeiras 500, e a soma é delas. A planilha leva até 20 mil.</span>
            {:else if antes?.r.total && r.total && !filtrado && r.colunas[0]?.tipo === 'texto'}<span class="sem-papel">O traço escuro é o valor {dizAntes(antes.p)}.</span>{/if}
          </p>
          <div class="so-papel fim">
            {#if dizFiltro}<p><b>Filtro.</b> {dizFiltro}.</p>{/if}
            {#if r.definicoes.length}<p><b>Como contamos.</b> {r.definicoes.join(' ')}</p>{/if}
            <p>Impresso por {sessao.eu?.usuario.nome} em {diaCheio(sessao.hoje)}.</p>
          </div>
        </div>
      {:else}
        {#if p.de > noventa.de}<Vazio titulo="Nada {noPeriodo(p, sessao.hoje)}" texto={m.diz}><button class="bt" onclick={() => vai(m.id, noventa, quem)}>Ver os últimos 90 dias</button></Vazio>
        {:else}{#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="relatorios" titulo="Este relatório se enche sozinho" texto="{m.diz} Ele nasce do que a clínica atende e recebe, sem ninguém preencher nada." botao="Ver os outros" onfaz={() => rota.vai('/relatorios/lista')} />{/await}{/if}
      {/if}
    {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
    {:else}<Osso n={9} />{/if}
  {:else if lista.erro}<Vazio titulo="Não deu para buscar" texto={lista.erro}><button class="bt tinta" onclick={lista.busca}>Tentar de novo</button></Vazio>
  {:else if lista.dado}<Vazio titulo="Este relatório não está no seu cargo" texto="Veja os que você pode abrir."><a class="bt" href="/relatorios/lista" {@attach liga}>Todos os relatórios</a></Vazio>
  {:else}<Osso n={9} />{/if}
</div>

{#if pop && m}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'qual'}<PopEscolhe itens={modelos} atual={m.id} de={x.de} onescolhe={(outro) => vai(outro, posto, quem)} onfecha={() => some(x)} />
    {:else if x.q === 'quando'}<PopPeriodo {p} de={x.de} onescolhe={(n) => vai(m.id, n, quem)} onfecha={() => some(x)} />
    {:else if x.q === 'filtro'}
      {const c = $derived(filtros.find((k) => k.i === x.i))}
      {#if c}<PopFiltro nome={c.nome} opcoes={c.v} sim={so[x.i] ?? []} de={x.de} onmuda={(n) => (so = { ...so, [x.i]: n })} onfecha={() => some(x)} />{/if}
    {:else if x.q === 'pergunta'}
      {#await import('../ia/PopPergunta.svelte') then { default: PopPergunta }}
        <PopPergunta hoje={sessao.hoje} relatorios={modelos.map(({ id, nome, diz }) => ({ id, nome, diz }))} pessoas={agenda.profissionais.map(({ id, nome }) => ({ id, nome }))} de={x.de} onfecha={() => some(x)}
          onabre={(e, desfez) => {
            const volta = location.pathname + location.search;
            vai(e.relatorio, e, e.quem ?? '');
            avisos.mostra(`Entendi assim: ${e.porque.replace(/\.$/, '')}`, () => { desfez(); rota.vai(volta, true); }, 'Voltar');
          }} />
      {/await}
    {:else if x.q === 'como' && r}
      <Pop capa="grafico" titulo="Como contamos" de={x.de} onfecha={() => some(x)}>{#snippet children()}<ul class="como">{#each r.definicoes as d (d)}<li>{d}</li>{/each}</ul>{/snippet}</Pop>
    {:else if x.q === 'papel' && r}{#await import('../papel/VerPapel.svelte') then { default: VerPapel }}<VerPapel titulo={r.nome} sub={alta(dizPeriodo(p, sessao.hoje))} folhas={[{ nome: r.nome, caminho: `/relatorios/${id}/papel${busca({ de: p.de, ate: p.ate, profissional_id: quem })}` }]} de={x.de} onfecha={() => some(x)} />{/await}
    {:else if x.q === 'leva' && t}<PopLeva linhas={t.linhas.length} {filtrado} arquivo={(k) => `/api/v1${chama(p, { formato: k })}`} de={x.de} onimprime={() => void imprime(x.de)} onfecha={() => some(x)} />{/if}
  {/key}
{/if}

<style>
  .receita:has(> :global(*)) {
    margin-bottom: 14px;
  }
  .nome {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: -4px 0 12px;
  }
  .nome > a {
    margin-left: -8px;
  }
  h2 {
    flex: 1;
    min-width: 0;
    font-size: 17px;
  }
  h2 button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    /* Alvo inteiro sem empurrar o nome nem a frase de baixo. */
    min-height: var(--alvo);
    margin: calc((25px - var(--alvo)) / 2) -6px;
    padding: 1px 6px;
    border-radius: var(--r-p);
    font: inherit;
    letter-spacing: inherit;
    text-align: left;
  }
  h2 button:hover {
    background: var(--nevoa);
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
    letter-spacing: 0;
  }
  .fato {
    text-align: right;
  }
  strong {
    display: block;
    font-size: 23px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    letter-spacing: -0.03em;
    line-height: 1.2;
  }
  .controle {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }
  .acha {
    flex: 0 1 250px;
    min-width: 150px;
  }
  .acha > :global(*) {
    width: 100%;
  }
  .ligado {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--link);
  }
  .n {
    display: grid;
    place-items: center;
    min-width: 18px;
    height: 18px;
    border-radius: 6px;
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 11.5px;
  }
  .corpo {
    transition: opacity 180ms;
  }
  .indo {
    opacity: 0.55;
  }
  .pe {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 16px;
    margin-top: 10px;
  }
  .corte {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--atencao);
  }
  .so-papel {
    display: none;
  }
  .como {
    display: grid;
    gap: 10px;
  }
  @media (max-width: 560px) {
    .longo {
      display: none;
    }
    .nome {
      flex-wrap: wrap;
    }
    h2 {
      flex-basis: 70%;
    }
    .fato {
      flex-basis: 100%;
      text-align: left;
    }
    .acha {
      flex: 1 1 100%;
    }
  }
  /* Página própria, para o número no pé e a folha deitada não vazarem para receita e recibo. */
  @page relatorio {
    size: A4;
    margin: 14mm 14mm 16mm;
    @bottom-right {
      content: counter(page) ' de ' counter(pages);
      font: 8pt Onest, sans-serif;
      color: var(--sobre-suave, #57534b);
    }
  }
  @page deitado {
    size: A4 landscape;
    margin: 12mm 14mm 15mm;
    @bottom-right {
      content: counter(page) ' de ' counter(pages);
      font: 8pt Onest, sans-serif;
      color: var(--sobre-suave, #57534b);
    }
  }
  @media print {
    .pagina {
      page: relatorio;
      padding: 0;
    }
    .deitada {
      page: deitado;
    }
    .so-papel {
      display: block;
      font-size: 9pt;
    }
    .nome {
      margin: 10pt 0 6pt;
    }
    .fato {
      display: flex;
      align-items: baseline;
      gap: 6pt;
      text-align: left;
    }
    strong {
      font-size: 15pt;
    }
    .pe {
      margin-top: 6pt;
      font-size: 8pt;
    }
    .fim {
      display: grid;
      gap: 3pt;
      margin-top: 8pt;
      color: var(--tinta-2);
      font-size: 8pt;
      break-inside: avoid;
    }
  }
</style>
