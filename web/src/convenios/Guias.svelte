<script lang="ts">
  import { tick, untrack } from 'svelte';
  import Chips from '../dinheiro/Chips.svelte';
  import { Fonte, vigia } from '../dinheiro/fonte.svelte';
  import { le, pede, recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { liga } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCurto } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Completa from './Completa.svelte';
  import Digita from './Digita.svelte';
  import { brancos, deQuem, doCadastro, donoDe, juntos, lugarDe, NO_PORTAL, outra, semCadastro, type Branco, type Espera, type Guia, type Guias } from './guia';

  /**
   * Para digitar no portal: as guias de uma operadora, prontas, uma ao lado da outra. Sem `so`, a pessoa escolhe de quem
   * são, e abre a que tem mais por fazer.
   */
  const { so }: { so?: Id } = $props();
  const q = new Fonte(async () => (await le<{ itens: Espera[] }>('/guias/quais')).itens);
  let escolhido = $state<Id | null>(null);
  const faltam = (e: Espera): number => e.n - e.digitadas;
  const quais = $derived([...(q.dado ?? [])].sort((a, b) => faltam(b) - faltam(a) || b.n - a.n));
  const de = $derived(so ?? escolhido ?? quais[0]?.id ?? null);
  let modo = $state<'enviar' | 'dia'>('enviar');
  let dia = $state<Dia>(sessao.hoje);
  const pedido = $derived(`convenio_id=${de}${modo === 'dia' ? `&dia=${dia}` : ''}`);
  const f = new Fonte(async () => {
    const p = pedido;
    return { ...(await le<Guias>(`/guias?${p}`)), pedido: p };
  });
  $effect(() => untrack(() => void (so || q.busca())));
  $effect(() => {
    void pedido;
    if (de) untrack(() => void f.busca());
  });
  $effect(() => vigia(['convenio', 'producao', 'autorizacao', 'paciente'], () => {
    if (!so) void q.busca();
    if (de) void f.busca();
  }));
  const gs = $derived(f.dado?.guias ?? []);
  const nome = $derived(gs[0]?.convenio ?? q.dado?.find((e) => e.id === de)?.nome ?? '');
  const digitadas = $derived(gs.filter((g) => g.digitada_em));
  const prontas = $derived(digitadas.filter((g) => !g.entregue && g.producao_id));
  const envia = sessao.pode('GerenciarLotesTiss') || sessao.pode('EditarFinanceiro');
  const incompleta = $derived(gs.find((x) => !x.entregue && doCadastro(x).length) ?? null);
  const falta = $derived(juntos(brancos(semCadastro(gs)).filter((b) => b.guias.length > 1)));
  let vez = $state<Id | null>(null);
  /** No celular a lista e a guia não cabem juntas: tocar abre a guia, e o botão de cima volta. */
  let dentro = $state(false);
  const g = $derived(gs.find((x) => x.id === vez) ?? gs.find((x) => !x.digitada_em) ?? gs[0] ?? null);
  let pop = $state.raw<{ q: 'papel'; pedido: string; de: Origem } | { q: 'envio'; de: Origem } | null>(null);
  let digita = $state<{ foca: () => void; preenche: (nome: string) => void }>();
  let lista = $state<HTMLElement>();
  const troca = (x: Guia): void => void (f.dado && (f.dado = { ...f.dado, guias: f.dado.guias.map((y) => (y.id === x.id ? x : y)) }));
  async function abre(id: Id): Promise<void> {
    vez = id;
    dentro = true;
    await tick();
    digita?.foca();
  }
  async function conserta(b: Branco): Promise<void> {
    await abre(b.guias[0]!.id);
    digita?.preenche(b.nome);
  }
  async function digitou(x: Guia, sim: boolean): Promise<void> {
    const segue = outra(gs, x.id);
    try {
      if (Boolean(x.digitada_em) !== sim) troca(await pede<Guia>('PUT', `/guias/${x.id}`, { versao: x.versao, digitada: sim }));
      if (!sim) return void (vez = x.id);
      if (segue) return abre(segue.id);
      vez = x.id;
      festa.mostra('Tudo digitado', `${plural(gs.length, 'guia', 'guias')} de ${x.convenio}`);
    } catch (e) {
      avisos.ruim(recado(e));
      void f.busca();
    }
  }
  function anda(e: KeyboardEvent): void {
    const d = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const b = [...(lista?.querySelectorAll<HTMLElement>('button') ?? [])];
    b[Math.max(0, Math.min(b.length - 1, b.indexOf(document.activeElement as HTMLElement) + d))]?.focus();
  }
  const estado = (x: Guia): { t: string; tom: string } => (x.digitada_em ? { t: 'Digitada', tom: 'feito' } : x.faltam.length ? { t: x.faltam.length === 1 ? `Falta ${x.faltam[0]!.nome}` : `Faltam ${x.faltam.length} campos`, tom: 'falta' } : { t: 'Pronta', tom: '' });
</script>

<div class={['pilha tudo', { dentro }]}>
  {#if !so && quais.length > 1}<Chips nome="De que convênio" opcoes={quais.map((e) => ({ v: e.id, t: faltam(e) ? `${e.nome}, ${faltam(e)}` : e.nome }))} valor={de} onmuda={(v) => { escolhido = v; vez = null; dentro = false; }} />{/if}
  {#if !so && q.dado && !quais.length}<Vazio titulo="Nenhum convênio ainda" texto="Quando a clínica atender um, as guias dele aparecem aqui já preenchidas." />
  {:else if q.erro && !de}<p class="erro" role="alert">{q.erro} <button class="bt link" onclick={q.busca}>Tentar de novo</button></p>
  {:else}
    <div class="alto">
      <h2 class="cresce">{#if gs.length}{digitadas.length === gs.length ? 'Tudo digitado' : `${plural(gs.length - digitadas.length, 'guia', 'guias')} para digitar`}{:else}{nome || 'Guias'}{/if}{#if gs.length}<small>{reais(gs.reduce((s, x) => s + x.valor, 0))} em {plural(gs.length, 'guia', 'guias')}{digitadas.length && digitadas.length < gs.length ? `, ${plural(digitadas.length, 'digitada', 'digitadas')}` : ''}</small>{/if}</h2>
      <Segmento nome="Quais guias" opcoes={[{ v: 'enviar', t: 'Por enviar' }, { v: 'dia', t: 'De um dia' }]} valor={modo} onmuda={(v) => { modo = v as typeof modo; vez = null; }} />
      {#if modo === 'dia'}<input class="entrada dia" type="date" aria-label="Dia das guias" max={sessao.hoje} bind:value={() => dia, (d) => { if (d) { dia = d; vez = null; } }} />{/if}
      {#if gs.length}<button class="bt" onclick={(e) => (pop = { q: 'papel', pedido, de: origemDe(e) })}>{gs.length === 1 ? 'Imprimir a guia' : `Imprimir as ${gs.length}`}</button>{/if}
      {#if envia && prontas.length}<button class={['bt', { tinta: digitadas.length === gs.length }]} onclick={(e) => (pop = { q: 'envio', de: origemDe(e) })}>Enviei {prontas.length === 1 ? 'a digitada' : `as ${prontas.length} digitadas`}</button>{/if}
    </div>
    {#if incompleta && f.dado}<div class="faltou">{#key incompleta.id}<Completa g={incompleta} quantas={gs.length} tabelas={f.dado.tabelas} onpronto={f.busca} />{/key}</div>{/if}
    {#if falta.length}
      <ul class="consertos" aria-label="O que falta em mais de uma guia">
        {#each falta.slice(0, 4) as b (b)}{const l = $derived(lugarDe(b.onde, b.guias[0]!))}
          <li class="sobe"><span class="cresce"><b>{b.nome}</b> {b.quantos > 1 ? 'faltam' : 'falta'} em {plural(b.guias.length, 'guia', 'guias')}{b.onde === 'paciente' || b.onde === 'profissional' ? ` de ${deQuem(b)}` : ''}</span>{#if l}<a class="bt" href={l.vai} {@attach liga}>{l.t}</a>{:else if b.onde === 'profissional'}<button class="bt" onclick={() => conserta(b)}>Preencher</button>{:else if b.onde !== 'guia'}<span class="apoio">A gerência preenche {donoDe(b.onde)}</span>{/if}</li>{/each}
      </ul>
    {/if}
    {#if g && f.dado}
      <div class={['mesa', { indo: f.dado.pedido !== pedido }]}>
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="lado" bind:this={lista} onkeydown={anda}>
          <ul>{#each gs as x (x.id)}{const e = $derived(estado(x))}
            <li><button aria-current={x.id === g.id || undefined} class={{ sim: x.id === g.id, foi: x.digitada_em }} onclick={() => abre(x.id)}><b class="corta">{x.paciente}</b><span class="corta">{x.servico}, {diaCurto(x.dia)}</span><i class={e.tom}>{e.t}</i></button></li>{/each}</ul>
          {#if f.dado.mais}<p class="apoio">São as primeiras 200. Escolha um dia para ver as outras.</p>{/if}
        </div>
        <div class="uma">
          <button class="bt solto volta" onclick={() => (dentro = false)}><Icone nome="esq" />Todas as guias</button>
          {#key g.id}<Digita bind:this={digita} {g} tabelas={f.dado.tabelas} temOutra={Boolean(outra(gs, g.id))} onmudou={(x) => (x ? troca(x) : void f.busca())} ondigitou={(sim) => digitou(g, sim)} onpapel={(o) => (pop = { q: 'papel', pedido: g.producao_id ? `producao=${g.producao_id}` : `visita=${g.compromisso_id}`, de: o })} />{/key}
        </div>
      </div>
    {:else if f.erro}<p class="erro" role="alert">{f.erro} <button class="bt link" onclick={f.busca}>Tentar de novo</button></p>
    {:else if f.dado}<Vazio titulo={modo === 'dia' ? 'Nenhuma guia neste dia' : 'Nada para digitar'} texto="Quando um atendimento deste convênio acaba, a guia dele aparece aqui já preenchida." />
    {:else}<Osso n={5} />{/if}
    <p class="miudo">{NO_PORTAL} Os campos seguem a guia do Padrão TISS da ANS, conteúdo e estrutura 202511 e tabelas 202611. Aqui não há arquivo eletrônico.</p>
  {/if}
</div>

{#if pop?.q === 'papel'}{const p = $derived(pop)}{#await import('./PapelDaGuia.svelte') then { default: PapelDaGuia }}<PapelDaGuia pedido={p.pedido} de={p.de} onfecha={() => (pop = null)} />{/await}
{:else if pop && de}{const p = $derived(pop)}{#await import('./PopLote.svelte') then { default: PopLote }}<PopLote faz="enviar" itens={prontas.map((x) => ({ id: x.producao_id!, dia: x.dia, paciente: { id: x.paciente_id, nome: x.paciente }, servico: x.servico, valor: x.valor, papel: null, sem_senha: x.faltam.some((y) => y.nome === 'Senha' || y.nome === 'Observação ou justificativa') }))} l={{ id: de, nome }} de={p.de} onfecha={() => (pop = null)} onpronto={() => { vez = null; void f.busca(); void (so || q.busca()); }} />{/await}{/if}

<style>
  .tudo {
    gap: 18px;
  }
  .alto {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
  }
  h2 {
    flex-basis: 220px;
  }
  h2 small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
    letter-spacing: 0;
  }
  .dia {
    width: auto;
    height: var(--alvo);
    min-height: 0;
  }
  .consertos {
    display: grid;
    gap: 2px;
    padding: 6px 8px 6px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .consertos li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 12px;
    min-height: var(--alvo-g);
  }
  /* Sem largura para os dois, quem preenche desce para a linha de baixo. */
  .consertos .cresce {
    flex-basis: 200px;
  }
  .mesa {
    display: grid;
    grid-template-columns: minmax(220px, 290px) minmax(0, 1fr);
    align-items: start;
    gap: 24px;
    transition: opacity 180ms;
  }
  .indo {
    opacity: 0.55;
  }
  .lado {
    position: sticky;
    top: 76px;
    max-height: calc(100vh - 110px);
    overflow-y: auto;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .lado li + li {
    border-top: 1px solid var(--linha);
  }
  .lado button {
    position: relative;
    display: grid;
    width: 100%;
    padding: 10px 14px;
    text-align: left;
    transition: background 180ms var(--curva);
  }
  .lado b {
    font-weight: 600;
  }
  .lado span,
  .lado i {
    color: var(--tinta-2);
    font-size: 12.5px;
    font-style: normal;
  }
  .lado .falta {
    color: var(--atencao);
    font-weight: 550;
  }
  .lado .foi b {
    color: var(--tinta-2);
    font-weight: 500;
  }
  .lado .sim {
    background: var(--suave);
  }
  .lado .sim::before {
    position: absolute;
    inset: 0 auto 0 0;
    width: 3px;
    background: var(--cor);
    content: '';
  }
  .lado .apoio {
    padding: 10px 14px;
  }
  @media (hover: hover) {
    .lado button:not(.sim):hover {
      background: var(--nevoa);
    }
  }
  .volta {
    display: none;
  }
  @media (max-width: 900px) {
    .mesa {
      grid-template-columns: minmax(0, 1fr);
    }
    .lado {
      position: static;
      max-height: none;
    }
    .tudo:not(.dentro) .uma,
    .dentro .lado,
    .dentro .consertos,
    .dentro .faltou {
      display: none;
    }
    .volta {
      display: inline-flex;
      margin: 0 0 10px -10px;
    }
  }
</style>
