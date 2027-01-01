<script lang="ts">
  import { onMount, tick } from 'svelte';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import { mesDe } from '../dinheiro/mes';
  import type { Convenio } from '../dinheiro/tipos';
  import AVincular from './AVincular.svelte';
  import Contas from './Contas.svelte';
  import Fila from './Fila.svelte';
  import { fazGuia, NO_PORTAL } from './guia';
  import { PARADAS, semOsSoltos, temAlgo } from './regra';
  import Soltas from './Soltas.svelte';
  import type { AVincular as Solto, Caminho, Glosa, Linha, Parada, Quando } from './tipos';
  import Trilho from './Trilho.svelte';
  import { le } from '../nucleo/api';
  import { reais } from '../nucleo/dinheiro';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import type { Id, Lista, Procedimento } from '../nucleo/tipos';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** O dinheiro de cada convênio como um caminho: feito, enviado, pago, e o desvio do que foi negado. */
  const este = mesDe(sessao.hoje);
  let mes = $state<Quando>('');
  let todas = $state(false);
  const aba = $derived(rota.pedacos[1] === 'negados' ? 'negados' : rota.pedacos[1] === 'guias' && fazGuia() ? 'guias' : 'caminho');
  const configura = sessao.pode('ConfigurarFaturamento');
  const f = new Fonte(async () => {
    const m = mes;
    return { mes: m, c: await le<Caminho>(`/convenios/caminho${m ? `?mes=${m}` : ''}`) };
  });
  const g = new Fonte(async () => (await le<Lista<Glosa>>(`/glosas?situacao=${todas ? 'todas' : 'abertas'}${mes ? `&mes=${mes}` : ''}`)).itens);
  /** Só quem responde a pergunta precisa das listas. */
  const h = new Fonte(async () => {
    const [cs, ps] = await Promise.all([tudo<Convenio>('/convenios'), tudo<Procedimento>('/procedimentos')]);
    return { convenios: cs.itens.filter((c) => c.ativo), servicos: ps.itens.filter((p) => p.ativo !== false).sort((a, b) => a.nome.localeCompare(b.nome, 'pt-BR')) };
  });
  /** O convênio que está só escrito nas fichas. Sem ele ligado, nada do resto anda. */
  const v = new Fonte(() => le<{ fichas: number; itens: Solto[] }>('/convenios/a-vincular'));
  function busca(): void {
    void f.busca();
    void g.busca();
    if (configura) void v.busca();
  }
  onMount(() => {
    busca();
    if (configura) void h.busca();
    return vigia(['producao', 'glosa', 'convenio', 'caixa', 'autorizacao', 'paciente'], busca);
  });
  const c = $derived(f.dado?.c);
  const linhas = $derived([...(c?.convenios ?? [])].sort((a, b) => Number(temAlgo(b)) - Number(temAlgo(a)) || a.nome.localeCompare(b.nome, 'pt-BR')));
  const maior = $derived(Math.max(0, ...linhas.flatMap((l) => PARADAS.map((p) => l[p]?.valor ?? 0))));
  let vez = $state.raw<{ id: Id; p: Parada } | null>(null);
  /** O que mais pede alguém agora: o que passou do prazo, o que já devia ter vindo, o que espera envio. */
  const primeira = $derived.by<{ id: Id; p: Parada } | null>(() => {
    const acha = (p: Parada, sim: (l: Linha) => unknown): { id: Id; p: Parada } | null => {
      const l = linhas.find(sim);
      return l ? { id: l.id, p } : null;
    };
    return acha('feito', (l) => l.feito?.passou) ?? acha('negado', (l) => l.negado?.passou || l.negado?.perto) ?? acha('feito', (l) => l.feito?.n) ?? acha('enviado', (l) => l.enviado?.n) ?? acha('pago', (l) => l.pago?.n);
  });
  const aberta = $derived(vez && linhas.some((l) => l.id === vez!.id) ? vez : primeira);
  const l = $derived(linhas.find((x) => x.id === aberta?.id));
  const soma = $derived((['feito', 'enviado', 'negado'] as const).map((p) => linhas.reduce((s, x) => s + (x[p]?.valor ?? 0), 0)));
  const paraContestar = $derived((g.dado ?? []).filter((x) => x.situacao === 'aberta').length);
  const soltas = $derived(semOsSoltos(c?.soltas ?? [], v.dado?.itens ?? []));
  function vaiMes(m: Quando): void {
    mes = m;
    busca();
  }
  let lista = $state<HTMLElement>();
  /** A lista abre embaixo do mapa. Se ficou fora da tela, como no celular, a página desce até ela. */
  async function abre(v: { id: Id; p: Parada }): Promise<void> {
    vez = v;
    await tick();
    if (lista && lista.getBoundingClientRect().top > innerHeight - 200) lista.scrollIntoView({ block: 'start', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
  /** Setas andam pelas paradas e pelos convênios, como num mapa de linhas. */
  function anda(e: KeyboardEvent): void {
    const b = (e.target as Element).closest<HTMLElement>('[data-parada]');
    const d = { ArrowRight: [1, 0], ArrowLeft: [-1, 0], ArrowDown: [0, 1], ArrowUp: [0, -1] }[e.key];
    if (!b || !d) return;
    const todos = [...(e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[data-parada]')];
    let alvo: HTMLElement | undefined;
    if (d[0]) alvo = todos[todos.indexOf(b) + d[0]];
    else {
      const i = linhas.findIndex((x) => x.id === b.dataset.linha) + d[1]!;
      const dele = todos.filter((x) => x.dataset.linha === linhas[i]?.id);
      alvo = dele.find((x) => x.dataset.parada === b.dataset.parada) ?? dele[0];
    }
    e.preventDefault();
    alvo?.focus();
  }
  // O endereço `?ficha=` vem de Serviços e preços.
  $effect(() => {
    const id = rota.parametros.get('ficha');
    if (id) rota.vai(`/convenios/${id}/regras`, true);
  });
</script>

<h1 class="so-leitor">Convênios</h1>
{#if !(aba === 'caminho' && c && !linhas.length)}<Faixa>
  <Abas naFaixa nome="O que ver" opcoes={[{ v: 'caminho', t: 'O caminho' }, ...(fazGuia() ? [{ v: 'guias' as const, t: 'Para digitar' }] : []), { v: 'negados', t: 'Negados', n: paraContestar || undefined }]} valor={aba} onmuda={(v) => rota.vai(v === 'caminho' ? '/convenios' : `/convenios/${v}`, true)} />
  <span class="cresce"></span>
  {#if aba !== 'guias'}<Segmento nome="Período" opcoes={[{ v: 'agora', t: 'Em aberto' }, { v: 'mes', t: 'Por mês' }]} valor={mes ? 'mes' : 'agora'} onmuda={(v) => vaiMes(v === 'mes' ? este : '')} />
  {#if mes}<EscolheMes {mes} max={este} onmuda={vaiMes} />{/if}{/if}
</Faixa>{/if}

<div class="pagina pilha">
  {#if aba === 'guias'}{#await import('./Guias.svelte') then { default: Guias }}<Guias />{/await}
  {:else if aba === 'negados'}<Fila f={g} {todas} ontodas={(t) => { todas = t; void g.busca(); }} onmudou={busca} />
  {:else if c && !linhas.length}
    {#if configura}
      <section class="comeca"><h2>O controle dos seus convênios começa aqui</h2><p class="apoio">Diga quem você atende. Daí em diante, cada consulta que acaba entra na conta de quem paga, com a guia preenchida e o prazo correndo. Quem só atende particular não precisa de nada disto.</p>
        {#await import('./Comeca.svelte') then { default: Comeca }}<Comeca onpronto={(r) => r.convenios.length && busca()} />{/await}
        <p class="miudo">{NO_PORTAL}</p></section>
    {:else}<Vazio titulo="Nenhum convênio ainda" texto="Quem cuida dos preços cadastra os convênios. Daí em diante, cada consulta que acaba entra sozinha na conta de quem paga." />{/if}
  {:else if c}
    {#if configura && v.dado?.itens.length}<AVincular itens={v.dado.itens} fichas={v.dado.fichas} onmudou={busca} />{/if}
    {#if configura && soltas.length && h.dado}<Soltas {soltas} convenios={h.dado.convenios} servicos={h.dado.servicos} mes={f.dado!.mes} onmudou={busca} />{/if}
    <p class="soma"><span><b>{reais(soma[0]!)}</b> por enviar</span><span><b>{reais(soma[1]!)}</b> por receber</span>{#if soma[2]}<span><b>{reais(soma[2])}</b> negados</span>{/if}</p>
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class={['mapa', { indo: f.dado!.mes !== mes }]} onkeydown={anda}>
      {#each linhas as x, i (x.id)}<Trilho l={x} {maior} {i} vez={aberta?.id === x.id ? aberta.p : null} onparada={(p) => abre({ id: x.id, p })} abre={() => rota.vai(`/convenios/${x.id}`)} />{/each}
    </div>
    {#if l && aberta}<section class="lista" bind:this={lista}>
      {#if aberta.p === 'negado'}<Fila f={g} de={l.id} nome={l.nome} {todas} ontodas={(t) => { todas = t; void g.busca(); }} onmudou={busca} />
      {:else}{#key `${aberta.id}${aberta.p}`}<Contas {l} parada={aberta.p} mes={f.dado!.mes} onmudou={busca} />{/key}{/if}
    </section>{/if}
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={3} alto={120} />{/if}
</div>

<style>
  .comeca {
    display: grid;
    gap: 18px;
    max-width: 720px;
  }
  .comeca > h2 {
    margin-bottom: -14px;
  }
  .lista {
    scroll-margin-top: 70px;
  }
  .mapa {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    overflow: hidden;
    transition: opacity 180ms;
  }
  .indo {
    opacity: 0.55;
  }
  .soma {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 22px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .soma b {
    color: var(--tinta);
    font-size: 15px;
    font-weight: 650;
    font-variant-numeric: tabular-nums;
  }
</style>
