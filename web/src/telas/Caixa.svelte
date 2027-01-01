<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount, tick, untrack } from 'svelte';
  import { aplica, doEstado, filtra, oque, quem, somas, type Coluna, type Estado, type Feito, type Sentido } from '../caixa/lista';
  import PopConfirmar from '../caixa/PopConfirmar.svelte';
  import PopOrigem from '../caixa/PopOrigem.svelte';
  import Rio from '../caixa/Rio.svelte';
  import { esperando, formaDe, LADOS, nomeCategoria, rio, type Lado } from '../caixa/rio';
  import Selo from '../caixa/Selo.svelte';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import { diasDo, mesDe, mesFalado, primeiroDia, somaMes, ultimoDia } from '../dinheiro/mes';
  import type { Lancamento, Mes, SomasCaixa } from '../dinheiro/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { reais } from '../nucleo/dinheiro';
  import { pedidos, type LancaPedido } from '../nucleo/pedidos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaCurto, diaDaSemana, diaFalado, SEMANA } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Dia, Lista } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Acha from '../pecas/novas/Acha.svelte';
  import { Adia } from '../pecas/novas/adia.svelte';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Lote from '../pecas/novas/Lote.svelte';
  import { Marca } from '../pecas/novas/marca.svelte';
  import Ordem from '../pecas/novas/Ordem.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Valor from '../pecas/novas/Valor.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import { temPapel, voltou } from '../recibos/regra';

  // Quem vem da Direção já chega no mês, no dia ou na parte que tocou.
  const pedido = rota.parametros;
  const chega = /^\d{4}-(0[1-9]|1[0-2])$/.test(pedido.get('mes') ?? '') ? pedido.get('mes')! : mesDe(sessao.hoje);
  const diaDe = (m: Mes): Dia => (m === mesDe(sessao.hoje) ? sessao.hoje : m < sessao.hoje ? ultimoDia(m) : primeiroDia(m));
  let mes = $state<Mes>(chega);
  /** O dia tocado no rio filtra a lista. Sem ele, a gota fica em hoje e a lista é o mês. */
  let so = $state<Dia | null>(diasDo(chega).find((d) => d === pedido.get('dia')) ?? null);
  const dia = $derived(so ?? diaDe(mes));
  let estado = $state<Estado>(pedido.get('dia') || pedidos.caixa ? 'tudo' : 'espera');
  let sentido = $state<Sentido>('tudo');
  const veio = Boolean(pedidos.caixa);
  let busca = $state(pedidos.caixa ?? '');
  pedidos.caixa = null;
  let ordem = $state<{ por: Coluna; desce: boolean }>({ por: 'dia', desce: false });
  const PAGINA = 50;
  let quantos = $state(PAGINA);
  const marca = new Marca();
  let controle = $state<HTMLElement>();
  const f = new Fonte(async () => {
    const m = mes;
    const r = await tudo<Lancamento, Lista<Lancamento> & { somas: SomasCaixa }>(`/caixa?de=${primeiroDia(m)}&ate=${ultimoDia(m)}&limite=3000`);
    return { mes: m, itens: r.itens, s: r.primeira.somas };
  });
  onMount(() => {
    const lado = pedido.get('ver') as Lado | null;
    void f.busca().then(async () => {
      // Quem veio atrás das parcelas de alguém já cai na lista.
      if (veio) {
        await tick();
        controle?.scrollIntoView({ block: 'start' });
      }
      if (lado && lado in LADOS && !pop) pop = { q: 'origem', lado, de: { x: innerWidth / 2, y: innerHeight / 3, w: 0, h: 0 } };
      if (f.dado && !so && !f.dado.itens.some((l) => l.situacao === 'previsto')) estado = 'tudo';
    });
    return vigia(['caixa', 'orcamento', 'repasse'], f.busca);
  });
  function vaiMes(m: Mes): void {
    mes = m;
    so = null;
    marca.limpa();
    quantos = PAGINA;
    if (m < mesDe(sessao.hoje) && estado === 'espera') estado = 'tudo';
    void f.busca();
  }

  /** O lote espera oito segundos antes de ir: no servidor, dinheiro confirmado só volta com PIN. */
  const lote = new Adia<Feito>(
    (x, saindo) =>
      x.faz === 'confirmar'
        ? pede('POST', `/caixa/${x.l.id}/confirmar`, { versao: x.l.versao, forma: x.forma, ...(x.l.tipo === 'entrada' && { taxa: x.taxa }), ...(x.dia !== sessao.hoje && { dia: x.dia }) }, { repete: true, segura: saindo })
        : pede('POST', `/caixa/${x.l.id}/cancelar`, { versao: x.l.versao, motivo: x.motivo }, { repete: true, segura: saindo }),
    async (falharam, erro) => {
      if (falharam.length) avisos.ruim(`${plural(falharam.length, 'lançamento ficou', 'lançamentos ficaram')} como estava. ${recado(erro)}`);
      await f.busca();
    },
  );
  const d = $derived(f.dado && { ...f.dado, itens: aplica(f.dado.itens, lote.itens, f.dado.mes), s: somas(f.dado.s, lote.itens, f.dado.mes) });
  const s = $derived(d?.s);
  const v = $derived(d ? rio(d.itens, d.mes, sessao.hoje) : []);
  const fila = $derived(d ? esperando(d.itens) : []);
  const atrasados = $derived(fila.filter((l) => l.dia < sessao.hoje));
  /** Dinheiro que já devia ter entrado vem antes do que devia ter saído: é o que dá para cobrar hoje. */
  const cobra = $derived(atrasados.filter((l) => l.tipo === 'entrada'));
  const deHoje = $derived(v.find((x) => x.dia === sessao.hoje));
  const nome = $derived(mesFalado(mes, sessao.hoje));
  const passou = $derived(mes < mesDe(sessao.hoje));
  const sobra = $derived(s ? s.entrou - s.taxas - s.saiu : 0);
  const fim = $derived(s ? sobra + (passou ? 0 : s.a_entrar - s.a_sair) : 0);
  const manchete = $derived.by(() => {
    if (!s) return '';
    if (passou) return `${alta(nome)} ${sobra >= 0 ? `deixou ${reais(sobra)}` : `faltou ${reais(-sobra)}`}`;
    if (deHoje?.entrou) return `${reais(deHoje.entrou)} ${deHoje.entrou === 100 ? 'entrou' : 'entraram'} hoje`;
    if (!d?.itens.length) return `${alta(nome)} ainda não tem lançamento`;
    return s.a_entrar ? `Faltam ${reais(s.a_entrar)} para entrar` : 'Tudo o que era para entrar entrou';
  });
  const lista = $derived(d ? filtra(d.itens, { estado, sentido, dia: so, busca, ordem }) : []);
  const atraso = $derived(lista.filter((l) => l.situacao === 'previsto' && l.dia < sessao.hoje).length);
  const vistos = $derived(lista.slice(0, quantos));
  const conta = (e: Estado): number => (d?.itens ?? []).filter((l) => doEstado(l, e) && (!so || l.dia === so)).length;
  const ABAS = $derived<{ v: Estado; t: string; n?: number }[]>([
    { v: 'espera', t: passou ? 'Ficou por confirmar' : 'Esperando confirmação', n: conta('espera') }, { v: 'feito', t: 'Confirmados', n: conta('feito') }, { v: 'cancelado', t: 'Cancelados', n: conta('cancelado') }, { v: 'tudo', t: 'Todos', n: conta('tudo') },
  ]);
  const edita = sessao.pode('EditarFinanceiro');
  const marcaveis = $derived(vistos.filter((l) => l.situacao === 'previsto').map((l) => l.id));
  const marcados = $derived((d?.itens ?? []).filter((l) => marca.ids.has(l.id) && l.situacao === 'previsto'));
  const temForma = $derived(vistos.some((l) => l.forma));
  const comCaixinha = $derived(edita && (estado === 'espera' || estado === 'tudo'));

  type Aberto = { q: 'ver' | 'confirmar' | 'cancelar' | 'devolver' | 'papel' | 'acertar' | 'desconto'; l: Lancamento; de: Origem } | { q: 'ultimos'; de: Origem } | { q: 'lancar'; de: Origem; inicial?: LancaPedido } | { q: 'lote'; faz: 'confirmar' | 'cancelar'; v: Lancamento[]; de: Origem } | { q: 'origem'; lado: Lado; de: Origem };
  let pop = $state.raw<Aberto | null>(null);
  // O pedido veio em palavras: a janela abre com o que foi dito.
  $effect(() => {
    const l = pedidos.lanca;
    if (!l) return;
    untrack(() => {
      pedidos.lanca = null;
      if (edita) pop = { q: 'lancar', de: origemDe(null), inicial: l };
    });
  });
  const some = (p: Aberto): void => void (pop === p && (pop = null));
  const ver = (l: Lancamento, de: Origem): void => void (pop = { q: 'ver', l, de });
  const irmas = (l: Lancamento): Lancamento[] => (l.orcamento_id ? (d?.itens ?? []).filter((x) => x.orcamento_id === l.orcamento_id && x.id !== l.id) : []);
  function noDia(x: Dia): void {
    so = x;
    estado = 'tudo';
    quantos = PAGINA;
  }
  function solta(): void {
    so = null;
    estado = fila.length ? 'espera' : 'tudo';
  }
  function vaiCobrar(): void {
    so = null;
    [estado, sentido, busca, ordem, quantos] = ['espera', 'entrada', '', { por: 'dia', desce: false }, PAGINA];
    void tick().then(() => controle?.scrollIntoView({ block: 'start' }));
  }
  const quando = (x: Dia): string => { const t = diaFalado(x, sessao.hoje); return t.includes(',') ? `${SEMANA[diaDaSemana(x)]!.slice(0, 3)}, ${diaCurto(x)}` : `${t}, ${diaCurto(x)}`; };
  const feitoAgora = $derived(lote.itens.length ? lote.itens[0]!.faz : null);
</script>

{#snippet numero(a: Lado, b: Lado, cor: string)}
  {#if s}
    <div class="quanto">
      <button aria-label="{LADOS[a].t}: {reais(s[a])}. Ver de onde" onclick={(e) => (pop = { q: 'origem', lado: a, de: origemDe(e) })}><span><i style:background={cor}></i>{LADOS[a].t}</span><Valor v={s[a]} /></button>
      <button class="falta" onclick={(e) => (pop = { q: 'origem', lado: b, de: origemDe(e) })}>{passou ? (b === 'a_entrar' ? 'Não entrou' : 'Não saiu') : LADOS[b].t} <b>{reais(s[b])}</b></button>
    </div>
  {/if}
{/snippet}

<h1 class="so-leitor">Caixa de {nome}</h1>
<Faixa>
  <EscolheMes {mes} onmuda={vaiMes} />
  {#if mes !== mesDe(sessao.hoje)}<button class="bt surge" onclick={() => vaiMes(mesDe(sessao.hoje))}>Este mês</button>{/if}
  <span class="cresce"></span>
  {#if sessao.tem('pix_automatico')}<button class="bt" onclick={(e) => (pop = { q: 'ultimos', de: origemDe(e) })}>Últimos Pix</button>{/if}{#if edita}<button class="bt" onclick={() => rota.vai('/extrato')}>Conferir com o banco</button>{/if}{#if sessao.tem('previsao_caixa')}<button class="bt" onclick={() => rota.vai('/adiante')}>Próximos 90 dias</button>{/if}<button class="bt" onclick={() => rota.vai('/devedores')}>Quem deve</button>{#if edita}<button class="bt tinta" onclick={(e) => (pop = { q: 'lancar', de: origemDe(e) })}>Lançar</button>{/if}
</Faixa>

<div class="pagina">
  <div class="avisos">{#await import('../recibos/DaReceita.svelte') then { default: DaReceita }}<DaReceita />{/await}</div>
  {#if sessao.tem('pix_automatico')}{#await import('../caixa/DoBanco.svelte') then { default: DoBanco }}<DoBanco onacha={(p) => { if (mesDe(p.dia) !== mes) vaiMes(mesDe(p.dia)); so = null; [estado, sentido, busca, quantos] = ['tudo', 'entrada', p.paciente?.nome ?? p.descricao, PAGINA]; void tick().then(() => controle?.scrollIntoView({ block: 'start' })); }} />{/await}{/if}
  {#if d && s && !d.itens.length && !passou}
    {#await import('../pecas/Previa.svelte') then { default: Previa }}<Previa ver="caixa" titulo="O seu mês aparece aqui" texto="Começa na primeira {pal.ato} paga, ou no que você lançar. O que ainda vai entrar já fica no lugar." botao={edita ? 'Lançar o primeiro' : undefined} onfaz={(e) => (pop = { q: 'lancar', de: origemDe(e) })} />{/await}
  {:else if d && s}
    <div class={['corpo', { indo: d.mes !== mes }]}>
      <section class="bandeja" aria-labelledby="t-mes">
        <header><h2 id="t-mes" class="cresce">{manchete}</h2>{#if cobra.length && !passou}<button class="bt atraso" onclick={vaiCobrar}>{reais(cobra.reduce((t, l) => t + l.valor, 0))} em atraso em {nome}, {plural(cobra.length, 'conta', 'contas')}</button>{/if}<span class="nota"><i class="listra"></i>Previsto, em listras</span></header>
        <div class="miolo">
          <div class="numeros">
            {@render numero('entrou', 'a_entrar', 'var(--cor)')}
            {@render numero('saiu', 'a_sair', 'var(--tinta-2)')}
            <div class="quanto"><p><span><i class="agua"></i>{passou ? 'Sobrou no mês' : 'Sobra até aqui'}</span><Valor v={sobra} /></p>
              <p class="falta">{#if passou}{s.taxas ? 'Já sem a taxa do cartão' : 'Nenhuma taxa cobrada'} {#if s.taxas}<b>{reais(s.taxas)}</b>{/if}{:else}{#if s.taxas}Já sem a taxa do cartão <b>{reais(s.taxas)}</b><br />{/if}Fim do mês, se tudo se confirmar <b>{fim < 0 ? '\u2212 ' : ''}{reais(Math.abs(fim))}</b>{/if}</p></div>
          </div>
          <Rio {v} {dia} onmuda={noDia} />
        </div>
      </section>

      {#if passou}{#await import('../caixa/DoMes.svelte') then { default: DoMes }}<DoMes {mes} onmudou={f.busca} />{/await}{/if}
      {#if mes <= mesDe(sessao.hoje)}{#await import('../pix/SemConta.svelte') then { default: SemConta }}<SemConta de={primeiroDia(mes)} ate={ultimoDia(mes)} />{/await}{/if}
      <section aria-label="Lançamentos">
        <div class="controle" bind:this={controle}>
          <Abas nome="Estado" opcoes={ABAS} valor={estado} onmuda={(e) => { estado = e; quantos = PAGINA; }} />
          <span class="cresce"></span>
          {#if so}<button class="bt dia surge" aria-label="Só {quando(so)}. Voltar ao mês" onclick={solta}>{alta(quando(so))}<Icone nome="x" /></button>{/if}
          <Segmento nome="Entra ou sai" opcoes={[{ v: 'tudo', t: 'Tudo' }, { v: 'entrada', t: 'Entra' }, { v: 'saida', t: 'Sai' }]} valor={sentido} onmuda={(x) => (sentido = x)} />
          <Acha nome="Procurar lançamento" dica="Nome, forma ou valor" bind:valor={busca} />
        </div>
        {#if lista.length}
          <Tabela nome="Lançamentos de {nome}" vez={vistos}>
            {#snippet alto()}
              {#if comCaixinha}<th class="marca"><Caixinha nome="Marcar todos os que esperam" sim={marcaveis.length > 0 && marcaveis.every((x) => marca.ids.has(x))} meio={marcados.length > 0} onmuda={() => marca.tudo(marcaveis)} /></th>{/if}
              <Ordem v="dia" {ordem} onmuda={(o) => (ordem = o)}>Data</Ordem>
              <Ordem v="quem" {ordem} onmuda={(o) => (ordem = o)}>De quem ou o quê</Ordem>
              <th class="larga">Categoria</th>{#if temForma}<th class="larga">Forma</th>{/if}<th>Estado</th>
              <Ordem v="valor" class="num" {ordem} onmuda={(o) => (ordem = o)}>Valor</Ordem>{#if edita && estado !== 'cancelado'}<th class="acao"><span class="so-leitor">Ação</span></th>{/if}
            {/snippet}
            {#snippet linhas()}
              {#each vistos as l (l.id)}
                {const entra = $derived(l.tipo === 'entrada')}
                <tr data-id={l.id} class={['toca', { sim: marca.ids.has(l.id), riscado: l.situacao === 'cancelado' }]} onclick={naLinha((e) => ver(l, origemDe(e.target as Element)))}>
                  {#if comCaixinha}<td class="marca">{#if l.situacao === 'previsto'}<Caixinha nome="Marcar {quem(l)}, {reais(l.valor)}" sim={marca.ids.has(l.id)} onmuda={(t) => marca.toca(l.id, marcaveis, t)} />{/if}</td>{/if}
                  <td class="tres apagado">{alta(quando(l.dia))}</td>
                  <td class="um"><button class="nome" onclick={(e) => ver(l, origemDe(e))}>{quem(l)}<span>{oque(l)}</span></button></td>
                  <td class="larga apagado">{nomeCategoria(l.categoria)}</td>
                  {#if temForma}<td class="larga apagado">{l.forma ? formaDe(l.forma) : ''}</td>{/if}
                  <td class="quatro"><Selo {l} /></td>
                  <td class="num dois">{entra ? '' : '\u2212 '}{reais(l.valor)}</td>
                  {#if edita && estado !== 'cancelado'}<td class="acao">{#if l.situacao === 'previsto'}<button class="bt" aria-label="{entra ? 'Entrou' : 'Saiu'}: {quem(l)}, {reais(l.valor)}" onclick={(e) => (pop = { q: 'confirmar', l, de: origemDe(e) })}>{entra ? 'Entrou' : 'Saiu'}</button>{:else if temPapel(l)}<button class="bt solto" aria-label="{entra ? 'Recibo' : 'Comprovante'}: {quem(l)}, {reais(l.valor)}" onclick={(e) => (pop = { q: 'papel', l, de: origemDe(e) })}>{entra ? 'Recibo' : 'Papel'}</button>{/if}</td>{/if}
                </tr>
              {/each}
            {/snippet}
          </Tabela>
          <div class="pe"><p class="apoio">{plural(lista.length, 'lançamento', 'lançamentos')}{estado === 'espera' && atraso ? `, ${plural(atraso, 'atrasado', 'atrasados')}` : ''}</p>
            {#if lista.length > quantos}<button class="bt" onclick={() => (quantos += PAGINA)}>Mostrar mais {Math.min(PAGINA, lista.length - quantos)}</button>{/if}
            {#if !passou && estado === 'espera'}<button class="bt link" onclick={() => { vaiMes(somaMes(mes, -1)); estado = 'espera'; }}>Ver o que ficou de {mesFalado(somaMes(mes, -1), sessao.hoje)}</button>{/if}</div>
        {:else}
          <div class="nada surge">
            {#if busca || sentido !== 'tudo'}<p>Nada com esse filtro.</p><button class="bt" onclick={() => { busca = ''; sentido = 'tudo'; }}>Limpar o filtro</button>
            {:else if so}<p>Nenhum lançamento em {diaFalado(so, sessao.hoje)}.</p><button class="bt" onclick={solta}>Voltar ao mês</button>
            {:else if estado === 'espera'}<p>Nada esperando confirmação. O que for lançado, ou nascer de um orçamento fechado, aparece aqui.</p>{#if !passou}<button class="bt" onclick={() => { vaiMes(somaMes(mes, -1)); estado = 'espera'; }}>Ver o que ficou de {mesFalado(somaMes(mes, -1), sessao.hoje)}</button>{/if}
            {:else if estado === 'cancelado'}<p>Nenhum lançamento cancelado neste mês.</p>
            {:else}<p>O mês ainda não tem lançamento.</p>{#if edita}<button class="bt" onclick={(e) => (pop = { q: 'lancar', de: origemDe(e) })}>Lançar o primeiro</button>{/if}{/if}
          </div>
        {/if}
      </section>
    </div>
  {:else if f.erro}<Vazio titulo="Não deu para buscar" texto={f.erro}><button class="bt tinta" onclick={f.busca}>Tentar de novo</button></Vazio>
  {:else}<Osso n={1} alto={330} /><Osso n={6} />{/if}
</div>

{#if feitoAgora && !lote.mandando}
  <Lote diz={plural(lote.itens.length, feitoAgora === 'confirmar' ? 'confirmado' : 'cancelado', feitoAgora === 'confirmar' ? 'confirmados' : 'cancelados')} sub={reais(lote.itens.reduce((t, x) => t + x.l.valor, 0))} espera={lote}>
    <button class="bt" onclick={() => { const ids = lote.itens.map((x) => x.l.id); lote.desfaz(); ids.forEach((x) => marca.ids.add(x)); }}>Desfazer</button><button class="bt solto" onclick={() => void lote.ja()}>Está certo</button>
  </Lote>
{:else if marcados.length}
  <Lote diz={plural(marcados.length, 'marcado', 'marcados')} sub={reais(marcados.reduce((t, l) => t + (l.tipo === 'entrada' ? l.valor : -l.valor), 0)).replace('-', '\u2212 ')} onlimpa={() => marca.limpa()}>
    <button class="bt tinta" onclick={(e) => (pop = { q: 'lote', faz: 'confirmar', v: marcados, de: origemDe(e) })}>Confirmar</button>
    <button class="bt critico" onclick={(e) => (pop = { q: 'lote', faz: 'cancelar', v: marcados, de: origemDe(e) })}>Cancelar</button>
  </Lote>
{/if}

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const p = pop}
    {#if p.q === 'ver'}{#await import('../caixa/PopLancamento.svelte') then { default: PopLancamento }}<PopLancamento l={p.l} irmas={irmas(p.l)} de={p.de} onfecha={() => some(p)} onvai={(q, l, de) => (pop = { q, l, de })} />{/await}
    {:else if p.q === 'confirmar'}<PopConfirmar l={p.l} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />
    {:else if p.q === 'devolver'}{#await import('../pix/PopDevolver.svelte') then { default: PopDevolver }}<PopDevolver id={p.l.id} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />{/await}
    {:else if p.q === 'acertar'}{#await import('../caixa/PopAcertar.svelte') then { default: PopAcertar }}<PopAcertar l={p.l} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />{/await}
    {:else if p.q === 'desconto'}{#await import('../caixa/PopDesconto.svelte') then { default: PopDesconto }}<PopDesconto l={p.l} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />{/await}
    {:else if p.q === 'cancelar'}{#await import('../caixa/PopCancelar.svelte') then { default: PopCancelar }}<PopCancelar l={p.l} de={p.de} onfecha={() => some(p)} onmudou={f.busca} />{/await}
    {:else if p.q === 'papel'}{#await import('../recibos/PopPago.svelte') then { default: PopPago }}<PopPago p={{ id: p.l.id, valor: p.l.valor, dia: p.l.dia, paciente: p.l.paciente, volta: voltou(p.l) }} titulo={p.l.descricao} de={p.de} onfecha={() => some(p)} />{/await}
    {:else if p.q === 'lote'}{#await import('../caixa/PopLote.svelte') then { default: PopLote }}<PopLote v={p.v} faz={p.faz} de={p.de} onfecha={() => some(p)} onpronto={(x) => { marca.limpa(); lote.poe(x); }} />{/await}
    {:else if p.q === 'ultimos'}{#await import('../caixa/PopUltimos.svelte') then { default: PopUltimos }}<PopUltimos de={p.de} onfecha={() => some(p)} onmudou={f.busca} />{/await}
    {:else if p.q === 'lancar'}{#await import('../caixa/PopLancar.svelte') then { default: PopLancar }}<PopLancar {dia} inicial={p.inicial} de={p.de} onfecha={() => some(p)} onmudou={(l) => { if (mesDe(l.dia) === mes) { so = null; estado = 'espera'; } void f.busca(); }} />{/await}
    {:else if p.q === 'origem' && d}<PopOrigem itens={d.itens} lado={p.lado} total={d.s[p.lado]} quando="Em {nome}. Toque numa parte para ver os lançamentos." de={p.de} onfecha={() => some(p)} onver={ver} />{/if}
  {/key}
{/if}

<style>
  .corpo {
    display: grid;
    gap: 14px;
    grid-template-columns: minmax(0, 1fr);
    transition: opacity 180ms;
  }
  .pagina > :global(.ossos + .ossos) {
    margin-top: 16px;
  }
  .avisos:has(> :global(*)) {
    margin-bottom: 14px;
  }
  .indo {
    opacity: 0.55;
  }
  header {
    flex-wrap: wrap;
  }
  header h2 {
    flex-basis: 170px;
    color: var(--tinta);
    font-size: 14px;
  }
  .nota {
    display: flex;
    align-items: center;
    gap: 7px;
    padding-right: 6px;
    font-size: 12.5px;
  }
  i {
    display: inline-block;
    width: 9px;
    height: 9px;
    border-radius: 3px;
  }
  .atraso {
    color: var(--atencao);
  }
  .listra {
    border: 1px solid var(--cor);
    background: repeating-linear-gradient(45deg, var(--suave) 0 2px, color-mix(in srgb, var(--cor) 34%, var(--papel)) 2px 4px);
  }
  .agua {
    border-top: 3px solid var(--cor);
    border-radius: 2px;
    background: color-mix(in srgb, var(--cor) 30%, var(--papel));
  }
  .numeros {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    margin-bottom: 14px;
  }
  .quanto:not(:first-child) {
    padding-left: 20px;
    border-left: 1px solid var(--linha);
  }
  .quanto span:first-child:not(:global(.valor)) {
    display: flex;
    align-items: center;
    gap: 7px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .quanto button {
    display: block;
    border-radius: 6px;
  }
  .quanto button:hover :global(.valor),
  .quanto button.falta:hover {
    color: var(--tinta);
  }
  .quanto button.falta {
    min-height: var(--alvo);
  }
  .falta {
    padding: 3px 0;
    color: var(--tinta-2);
    font-size: 13px;
  }
  b {
    color: var(--tinta);
    font-weight: 600;
  }
  .controle {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
    scroll-margin-top: 4px;
  }
  .dia {
    border-color: var(--cor);
    background: var(--suave);
    color: var(--tinta);
    white-space: nowrap;
  }
  .riscado .num {
    color: var(--tinta-3);
    text-decoration: line-through;
  }
  .acao .bt {
    min-width: 74px;
  }
  .pe {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 4px 2px;
  }
  .pe .link {
    margin-left: auto;
  }
  .nada {
    display: grid;
    justify-items: start;
    gap: 12px;
    padding: 22px 18px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    color: var(--tinta-2);
  }
  @media (max-width: 760px) {
    .controle > :global(.abas) {
      flex: 1 1 100%;
      margin-inline: -11px;
    }
    .controle > .cresce {
      display: none;
    }
    .numeros {
      grid-template-columns: 1fr 1fr;
      row-gap: 12px;
    }
    .quanto:nth-child(2) {
      padding-left: 14px;
    }
    .quanto:nth-child(3) {
      grid-column: 1 / -1;
      padding: 10px 0 0;
      border-left: 0;
      border-top: 1px solid var(--linha);
    }
    .bandeja .miolo {
      padding: 12px 10px;
    }
    .nota {
      display: none;
    }
    .pe {
      flex-wrap: wrap;
    }
  }
</style>
