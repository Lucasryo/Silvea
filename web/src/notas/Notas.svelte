<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import EscolheMes from '../dinheiro/EscolheMes.svelte';
  import { Fonte, tudo, vigia } from '../dinheiro/fonte.svelte';
  import { mesDe, mesFalado, primeiroDia, somaMes, ultimoDia } from '../dinheiro/mes';
  import type { Mes } from '../dinheiro/tipos';
  import { ehErro, le, pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { procura, reais } from '../nucleo/dinheiro';
  import { uuid7 } from '../nucleo/id';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { diaCheio, diaCurto, somaDias } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Id, Lista } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Caixinha from '../pecas/novas/Caixinha.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Lote from '../pecas/novas/Lote.svelte';
  import { Marca } from '../pecas/novas/marca.svelte';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Falta from './Falta.svelte';
  import PopNota from './PopNota.svelte';
  import { desdeQuando, dizNoCpf, estadoDe, porPessoa } from './regra';
  import type { Faltam, Nota, PorFazer, Respostas, Situacao } from './tipos';

  /** Do pagamento sem nota até a emitida. O que pede uma pessoa vem primeiro, e a recusada antes de todas. */
  type Ver = 'fazer' | 'aberto' | 'emitidas' | 'canceladas';
  const GRUPO: Record<Exclude<Ver, 'fazer'>, Situacao[]> = { aberto: ['recusada', 'rascunho', 'na_fila'], emitidas: ['emitida'], canceladas: ['cancelada', 'substituida'] };
  const faz = $derived(sessao.pode('EditarFinanceiro') && sessao.tem('nota_fiscal'));
  let ver = $state<Ver>(sessao.tem('nota_fiscal') ? 'fazer' : 'emitidas');
  let mes = $state<Mes>(mesDe(sessao.hoje));
  let acha = $state('');
  const marca = new Marca();

  const respostas = new Fonte(() => le<Respostas>('/notas/configuracao'));
  const fazer = new Fonte(async () => {
    const m = mes;
    return { mes: m, ...(await le<Faltam>(`/notas/por-fazer?de=${primeiroDia(m)}&ate=${ultimoDia(m)}`)) };
  });
  const aberto = new Fonte(async () => (await Promise.all(GRUPO.aberto.map((s) => tudo<Nota>(`/notas?situacao=${s}`)))).flatMap((x) => x.itens));
  /** Emitidas crescem para sempre: vêm de cinquenta em cinquenta. */
  let paginas = $state(1);
  const saidas = new Fonte(async () => {
    const v = ver;
    if (v !== 'emitidas' && v !== 'canceladas') return { v, itens: [] as Nota[], mais: false };
    const partes = await Promise.all(GRUPO[v].map(async (s) => {
      const itens: Nota[] = [];
      let c: string | null | undefined;
      for (let i = 0; i < paginas; i++) {
        const p: Lista<Nota> = await le<Lista<Nota>>(`/notas?situacao=${s}${c ? `&cursor=${c}` : ''}`);
        itens.push(...p.itens);
        c = p.cursor;
        if (!c) break;
      }
      return { itens, mais: Boolean(c) };
    }));
    return { v, itens: partes.flatMap((p) => p.itens).sort((a, b) => (a.criada_em < b.criada_em ? 1 : -1)), mais: partes.some((p) => p.mais) };
  });
  const busca = (): void => {
    void respostas.busca();
    void aberto.busca();
    void saidas.busca();
    void fazer.busca();
  };
  $effect(() => vigia(['nota', 'caixa'], busca));
  $effect(() => void respostas.busca());
  $effect(() => void aberto.busca());
  $effect(() => { void mes; void fazer.busca(); });
  $effect(() => { void [ver, paginas]; void saidas.busca(); });

  const serve = $derived(procura(acha));
  const pagos = $derived((fazer.dado?.itens ?? []).filter((x) => serve(`${x.paciente ?? ''} ${x.pagador ?? ''} ${x.descricao}`, x.valor)));
  const base = $derived(ver === 'aberto' ? aberto.dado : saidas.dado?.v === ver ? saidas.dado.itens : null);
  const notas = $derived((base ?? []).filter((n) => serve(`${n.numero_nfse ?? ''} ${n.tomador.nome} ${n.paciente ?? ''}`, n.valor)));
  const fonte = $derived(ver === 'fazer' ? fazer : ver === 'aberto' ? aberto : saidas);
  const falta = $derived(respostas.dado?.falta ?? []);
  /** Antes do dia, a classificação que falta ainda não impede nada: só avisa. Confirmada, some. */
  const vemAi = $derived.by(() => {
    const r = respostas.dado;
    if (!r?.config || r.config.classe) return null;
    const dia = desdeQuando(r.config, r.ibscbs);
    return dia > sessao.hoje && dia <= somaDias(sessao.hoje, 90) ? dia : null;
  });
  const teste = $derived(respostas.dado?.config?.ambiente === 2);
  const recusadas = $derived((aberto.dado ?? []).filter((n) => n.situacao === 'recusada').length);
  const PAGINA = 50;
  let quantos = $state(PAGINA);
  const vistos = $derived(pagos.slice(0, quantos));
  const ordem = $derived(vistos.map((x) => x.id));
  const marcados = $derived((fazer.dado?.itens ?? []).filter((x) => marca.ids.has(x.id)));
  const grupos = $derived(porPessoa(marcados));
  const opcoes = $derived<{ v: Ver; t: string }[]>([
    ...(sessao.tem('nota_fiscal') ? [{ v: 'fazer' as const, t: 'Sem nota' }] : []),
    { v: 'aberto', t: aberto.dado?.length ? `Abertas, ${aberto.dado.length}` : 'Abertas' },
    { v: 'emitidas', t: 'Emitidas' },
    { v: 'canceladas', t: 'Canceladas' },
  ]);

  type Aberto = { q: 'nota'; n: Nota; de: Origem } | { q: 'nova'; x: PorFazer; de: Origem } | { q: 'config' | 'certificado'; de: Origem | undefined };
  let pop = $state.raw<Aberto | null>(null);
  /** O aviso do Hoje chega com a configuração já aberta. */
  $effect(() => {
    const q = rota.parametros.get('abre');
    if (q !== 'config' && q !== 'certificado') return;
    rota.vai('/notas', true);
    if (sessao.pode('ConfigurarFaturamento') && sessao.tem('nota_fiscal')) pop = { q, de: undefined };
  });
  const some = (x: Aberto): void => void (pop === x && (pop = null));
  let indo = $state<Id | 'lote' | null>(null);
  function muda(v: Ver): void {
    ver = v;
    paginas = 1;
    quantos = PAGINA;
    marca.limpa();
  }
  async function fazUma(x: PorFazer, de: Origem): Promise<void> {
    if (indo) return;
    if (x.falta_cpf || !x.paciente_id) return void (pop = { q: 'nova', x, de });
    indo = x.id;
    try {
      const n = await pede<Nota>('POST', '/notas', { id: uuid7(), lancamentos: [x.id] }, { repete: true });
      pop = { q: 'nota', n, de };
      busca();
    } catch (e) {
      if (ehErro(e, 'falta_cpf', 'falta_tomador')) pop = { q: 'nova', x, de };
      else avisos.ruim(recado(e));
      if (ehErro(e, 'ja_tem_nota', 'nao_entrou')) busca();
    }
    indo = null;
  }
  /** Uma por vez, e para na primeira que falhar: o que já nasceu fica, e o resto continua marcado. */
  async function fazTodas(): Promise<void> {
    if (indo) return;
    indo = 'lote';
    let feitas = 0;
    const total = grupos.notas.length;
    const fora = grupos.semCpf.length;
    try {
      for (const g of grupos.notas) {
        await pede<Nota>('POST', '/notas', { id: uuid7(), lancamentos: g.ids }, { repete: true });
        feitas++;
        g.ids.forEach((i) => marca.ids.delete(i));
      }
      avisos.mostra(`${plural(feitas, 'nota pronta', 'notas prontas')} para conferir${fora ? `. ${plural(fora, 'pagamento ficou', 'pagamentos ficaram')} sem nota, por falta de CPF` : ''}`);
      muda('aberto');
    } catch (e) {
      avisos.ruim(`${feitas ? `${feitas} de ${total} ficaram prontas. ` : ''}${recado(e)}`);
    }
    indo = null;
    busca();
  }
</script>

{#if falta.length && sessao.tem('nota_fiscal')}
  <section class="bandeja aviso" aria-labelledby="t-falta">
    <header><h2 id="t-falta" class="cresce">{falta.length === 1 && falta[0]!.o_que === 'emissor' ? 'Tudo pronto do seu lado' : 'Falta para a nota sair'}</h2></header>
    <div class="miolo"><Falta {falta} onabre={(q, de) => (pop = { q, de })} /></div>
  </section>
{/if}
{#if vemAi && sessao.tem('nota_fiscal')}
  <p class="recusa vem surge"><span class="cresce">Em {diaCheio(vemAi)} a nota passa a levar IBS e CBS. Falta confirmar a classificação com o contador.</span>{#if sessao.pode('ConfigurarFaturamento')}<button class="bt" onclick={(e) => (pop = { q: 'config', de: origemDe(e) })}>Conferir</button>{/if}</p>
{/if}
<div class="controle">
  <Segmento nome="Situação" {opcoes} valor={ver} onmuda={muda} />
  {#if ver === 'fazer'}<EscolheMes {mes} onmuda={(m) => { mes = m; quantos = PAGINA; marca.limpa(); }} max={mesDe(sessao.hoje)} />{/if}
  <span class="cresce"></span>
  {#if teste}<span class="etiqueta atencao">Em teste, não vale</span>{/if}
  <Acha nome="Procurar" dica="Nome ou valor" bind:valor={acha} />
  {#if sessao.pode('ConfigurarFaturamento') && sessao.tem('nota_fiscal')}<button class="bt" onclick={(e) => (pop = { q: 'config', de: origemDe(e) })}>Configurar</button>{/if}
</div>
{#if ver !== 'aberto' && recusadas}<p class="recusa surge"><span class="cresce">{plural(recusadas, 'nota recusada espera', 'notas recusadas esperam')} correção.</span><button class="bt" onclick={() => muda('aberto')}>Ver</button></p>{/if}

{#if fonte.erro && !fonte.dado}<Vazio titulo="Não deu para buscar" texto={fonte.erro}><button class="bt tinta" onclick={fonte.busca}>Tentar de novo</button></Vazio>
{:else if ver === 'fazer'}
  {#if !fazer.dado}<Osso n={6} />
  {:else if pagos.length}
    <Tabela nome="Pagamentos sem nota de {mesFalado(mes, sessao.hoje)}" vez={vistos}>
      {#snippet alto()}{#if faz}<th class="marca"><Caixinha nome="Marcar todos" sim={ordem.every((x) => marca.ids.has(x))} meio={marcados.length > 0} onmuda={() => marca.tudo(ordem)} /></th>{/if}<th>Entrou em</th><th>De quem</th><th class="larga">Sai no nome de</th><th>Cadastro</th><th class="num">Valor</th>{#if faz}<th class="acao"><span class="so-leitor">Ação</span></th>{/if}{/snippet}
      {#snippet linhas()}
        {#each vistos as x (x.id)}
          <tr data-id={x.id} class={[{ toca: faz, sim: marca.ids.has(x.id) }]} onclick={faz ? naLinha((e) => fazUma(x, origemDe(e.target as Element))) : undefined}>
            {#if faz}<td class="marca"><Caixinha nome="Marcar {x.paciente ?? x.descricao}, {reais(x.valor)}" sim={marca.ids.has(x.id)} onmuda={(t) => marca.toca(x.id, ordem, t)} /></td>{/if}
            <td class="tres apagado">{diaCurto(x.dia)}</td>
            <td class="um">{#if faz}<button class="nome" onclick={(e) => fazUma(x, origemDe(e))}>{x.paciente ?? `Sem ${pal.um}`}<span>{x.descricao}</span></button>{:else}<span class="nome">{x.paciente ?? `Sem ${pal.um}`}<span>{x.descricao}</span></span>{/if}</td>
            <td class="larga apagado">{x.pagador && x.pagador !== x.paciente ? x.pagador : ''}</td>
            <td class="quatro">{#if !x.paciente_id}<span class="etiqueta atencao">Falta o nome</span>{:else if x.falta_cpf}<span class="etiqueta atencao">Falta CPF</span>{:else}<span class="etiqueta feito">Pronto</span>{/if}</td>
            <td class="num dois">{reais(x.valor)}</td>
            {#if faz}<td class="acao"><button class="bt" disabled={indo !== null} aria-label="Fazer a nota: {x.paciente ?? x.descricao}, {reais(x.valor)}" onclick={(e) => fazUma(x, origemDe(e))}>{indo === x.id ? 'Fazendo' : 'Fazer nota'}</button></td>{/if}
          </tr>
        {/each}
      {/snippet}
    </Tabela>
    <div class="pe linha"><p class="apoio cresce">{plural(pagos.length, 'pagamento', 'pagamentos')} sem nota, {reais(pagos.reduce((s, x) => s + x.valor, 0))}. O que o convênio paga não entra aqui.{fazer.dado.no_cpf ? ` ${dizNoCpf(fazer.dado.no_cpf)}` : ''}{fazer.dado.itens.length >= 500 ? ' Só os 500 mais novos aparecem.' : ''}</p>{#if pagos.length > quantos}<button class="bt" onclick={() => (quantos += PAGINA)}>Mostrar mais {Math.min(PAGINA, pagos.length - quantos)}</button>{/if}</div>
  {:else}<div class="nada surge">{#if acha}<p>Nada com esse filtro.</p><button class="bt" onclick={() => (acha = '')}>Limpar o filtro</button>
      {:else}<p>{fazer.dado.no_cpf ? `Nada a fazer em ${mesFalado(mes, sessao.hoje)}. ${dizNoCpf(fazer.dado.no_cpf)}` : `Todo pagamento de ${mesFalado(mes, sessao.hoje)} já tem nota. O próximo que entrar no caixa aparece aqui.`}</p><button class="bt" onclick={() => (mes = somaMes(mes, -1))}>Ver {mesFalado(somaMes(mes, -1), sessao.hoje)}</button>{/if}</div>{/if}
{:else if !base}<Osso n={6} />
{:else if notas.length}
  <Tabela nome="Notas, {opcoes.find((o) => o.v === ver)?.t}" vez={notas}>
    {#snippet alto()}<th>Número</th><th>Para quem</th><th class="larga">{pal.Um}</th><th>Dia</th><th>Situação</th><th class="num">Valor</th>{/snippet}
    {#snippet linhas()}
      {#each notas as n (n.id)}
        {const e = $derived(estadoDe(n))}
        <tr data-id={n.id} class={['toca', { riscado: ver === 'canceladas' }]} onclick={naLinha((x) => (pop = { q: 'nota', n, de: origemDe(x.target as Element) }))}>
          <td class="tres apagado">{n.numero_nfse ?? n.numero ?? 'Sem número'}</td>
          <td class="um"><button class="nome" onclick={(x) => (pop = { q: 'nota', n, de: origemDe(x) })}>{n.tomador.nome}<span>{n.situacao === 'recusada' || (n.situacao === 'rascunho' && n.recusa_codigo === 'sem_assinatura') ? n.recusa_texto : n.situacao === 'na_fila' && n.saindo ? 'esperando a resposta' : n.substitui && ver === 'aberto' ? 'no lugar de outra' : ''}</span></button></td>
          <td class="larga apagado">{n.paciente && n.paciente !== n.tomador.nome ? n.paciente : ''}</td>
          <td class="apagado">{diaCurto(n.competencia)}</td>
          <td class="quatro"><span class={['etiqueta', e.tom]}>{e.t}</span>{#if n.ambiente === 2}<span class="etiqueta">Teste</span>{/if}</td>
          <td class="num dois">{reais(n.valor)}</td>
        </tr>
      {/each}
    {/snippet}
  </Tabela>
  <div class="pe linha"><p class="apoio cresce">{plural(notas.length, 'nota', 'notas')}{ver === 'canceladas' ? '' : `, ${reais(notas.reduce((s, n) => s + n.valor, 0))}`}</p>{#if ver !== 'aberto' && saidas.dado?.mais}<button class="bt" disabled={saidas.indo} onclick={() => paginas++}>Mostrar mais</button>{/if}</div>
{:else}<div class="nada surge">{#if acha}<p>Nada com esse filtro.</p><button class="bt" onclick={() => (acha = '')}>Limpar o filtro</button>
    {:else if ver === 'aberto'}<p>Nenhuma nota esperando você. As que nascem de um pagamento, as recusadas e as que estão na fila ficam aqui.</p>{#if faz}<button class="bt" onclick={() => muda('fazer')}>Ver os pagamentos sem nota</button>{/if}
    {:else if ver === 'emitidas'}<p>Nenhuma nota emitida ainda. Quando o governo aceitar, ela fica aqui com o número e o XML.</p>{#if !sessao.tem('nota_fiscal')}<button class="bt" onclick={() => rota.vai('/caixa')}>Abrir o caixa</button>{/if}
    {:else}<p>Nenhuma nota cancelada, trocada ou descartada.</p>{/if}</div>
{/if}

{#if marcados.length && ver === 'fazer'}
  <Lote diz={plural(marcados.length, 'marcado', 'marcados')} sub="{reais(marcados.reduce((s, x) => s + x.valor, 0))}{grupos.semCpf.length ? `, ${grupos.semCpf.length} sem CPF` : ''}" onlimpa={() => marca.limpa()}>
    <button class="bt tinta" disabled={!grupos.notas.length || indo !== null} title="Uma nota para cada pessoa" onclick={fazTodas}>{indo === 'lote' ? 'Fazendo' : grupos.notas.length ? `Fazer ${plural(grupos.notas.length, 'nota', 'notas')}` : 'Falta o CPF'}</button>
  </Lote>
{/if}

{#if pop}
  {#key pop}
    <!-- svelte-ignore state_referenced_locally -->
    {const x = pop}
    {#if x.q === 'nota'}<PopNota n={x.n} de={x.de} onfecha={() => some(x)} onmudou={busca} />
    {:else if x.q === 'nova'}{#await import('./PopNova.svelte') then { default: PopNova }}<PopNova ids={[x.x.id]} valor={x.x.valor} nome={x.x.pagador ?? x.x.paciente ?? ''} de={x.de} onfecha={() => some(x)} onfez={(n) => { pop = { q: 'nota', n, de: x.de }; busca(); }} />{/await}
    {:else if x.q === 'config'}{#await import('./PopConfig.svelte') then { default: PopConfig }}<PopConfig de={x.de} onfecha={() => some(x)} onmudou={respostas.busca} />{/await}
    {:else}{#await import('./PopCertificado.svelte') then { default: PopCertificado }}<PopCertificado de={x.de} onfecha={() => { some(x); void respostas.busca(); }} />{/await}{/if}
  {/key}
{/if}

<style>
  .aviso {
    margin-bottom: 14px;
  }
  .aviso h2 {
    color: var(--tinta);
    font-size: 14px;
  }
  .controle {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }
  @media (max-width: 480px) {
    .controle :global([role='radiogroup'] button) {
      padding-inline: 10px;
    }
  }
  @media (max-width: 360px) {
    .controle :global([role='radiogroup'] button) {
      padding-inline: 5px;
    }
  }
  .recusa {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 10px;
    padding: 5px 6px 5px 14px;
    border-radius: var(--r);
    background: var(--critico-suave);
    color: var(--critico);
    font-weight: 550;
  }
  .vem {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .riscado .num {
    color: var(--tinta-3);
    text-decoration: line-through;
  }
  .quatro .etiqueta + .etiqueta {
    margin-left: 4px;
  }
  .pe {
    padding: 10px 2px;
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
</style>
