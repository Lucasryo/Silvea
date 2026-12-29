<script lang="ts">
  import { onDestroy } from 'svelte';
  import { naFala, pal } from '../areas/palavras.svelte';
  import { busca as q, ehErro, le, pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Desfazer from '../pecas/Desfazer.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import PopCampo from './PopCampo.svelte';
  import { andando, dizEmBranco, dizParte, PARTES, partes, quantos, troca, type Importacao, type Linha, type SituacaoLinha } from './regra';

  /** Uma planilha, do arquivo ao fim: o que entendi de cada coluna, o que cada linha vai virar, e só então entra. */
  const { id, onmudou }: { id: Id; onmudou: () => void } = $props();
  let v = $state.raw<Importacao | null>(null);
  let mapa = $state.raw<(string | null)[]>([]);
  let erro = $state('');
  let indo = $state(false);
  let so = $state<SituacaoLinha | ''>('');
  let linhas = $state.raw<Linha[]>([]);
  let mais = $state<number | null>(null);
  let abre = $state<number | null>(null);
  let pop = $state.raw<{ q: 'campo'; i: number; de: Origem } | { q: 'volta'; de: Origem } | null>(null);
  let t: ReturnType<typeof setTimeout> | undefined;
  let vivo = true;
  onDestroy(() => {
    vivo = false;
    clearTimeout(t);
  });
  const mudou = $derived(Boolean(v && mapa.some((c, i) => c !== v!.colunas[i]!.campo)));
  const faltam = $derived((v?.campos ?? []).filter((c) => c.obrigatorio && !mapa.includes(c.id)));
  const novas = $derived(v?.contas.nova ?? 0);
  const p = $derived(v ? partes(v) : []);

  function chegou(n: Importacao): void {
    const antes = v?.situacao;
    v = n;
    mapa = n.colunas.map((c) => c.campo);
    clearTimeout(t);
    if (andando(n.situacao)) {
      if (vivo) t = setTimeout(() => void busca(), 1000);
      return;
    }
    if (antes !== n.situacao) {
      // O que precisa de olho vem aberto. Sem problema nenhum, mostra o que vai entrar.
      so = (['erro', 'ficou', 'nova', 'entrou', 'voltou', 'repete'] as const).find((s) => n.contas[s]) ?? '';
      void buscaLinhas(null);
      onmudou();
      if (antes === 'entrando' && n.contas.entrou) festa.mostra(`${naFala(quantos(n.contas.entrou, n.tipo))} na clínica`, 'Se algo estiver errado, dá para desfazer tudo de uma vez.');
    }
    // Entendeu todas as colunas que precisa: já confere sozinho. Conferir não grava nada.
    if (n.situacao === 'lida' && !n.faltam.length) void confere();
  }
  async function busca(): Promise<void> {
    try {
      const n = await le<Importacao>(`/importacoes/${id}`);
      if (vivo) chegou(n);
      erro = '';
    } catch (e) {
      erro = recado(e);
      if (vivo && v && andando(v.situacao)) t = setTimeout(() => void busca(), 3000);
    }
  }
  void busca();
  async function buscaLinhas(cursor: number | null): Promise<void> {
    if (!so) return void (linhas = []);
    const qual = so;
    const r = await le<{ itens: Linha[]; cursor: number | null }>(`/importacoes/${id}/linhas${q({ situacao: qual, cursor })}`).catch(() => null);
    if (!r || qual !== so) return;
    linhas = cursor ? [...linhas, ...r.itens] : r.itens;
    mais = r.cursor;
  }
  async function anda(rota: string, corpo: object): Promise<void> {
    indo = true;
    erro = '';
    try {
      await pede('POST', `/importacoes/${id}/${rota}`, { versao: v!.versao, ...corpo });
      await busca();
    } catch (e) {
      erro = recado(e);
      if (ehErro(e, 'versao_antiga', 'passo_errado')) await busca();
    }
    indo = false;
  }
  const confere = (): Promise<void> => anda('conferir', { colunas: mapa });
  const FAZENDO: Partial<Record<Importacao['situacao'], string>> = { conferindo: 'Conferindo cada linha', entrando: 'Trazendo para a clínica', desfazendo: 'Tirando o que entrou' };
</script>

{#if v}
  {#if andando(v.situacao)}
    <section class="andando sobe" role="status">
      <strong>{v.andou.toLocaleString('pt-BR')}<small> de {v.total.toLocaleString('pt-BR')}</small></strong>
      <p>{FAZENDO[v.situacao]}. Pode sair desta tela: continua sozinho.</p>
      <span class="trilho"><i style:transform="scaleX({v.total ? v.andou / v.total : 0})"></i></span>
    </section>
  {:else}
    {#if v.situacao === 'lida' || v.situacao === 'conferida'}
      <section class="colunas" aria-label="O que entendi de cada coluna">
        <h2>O que entendi de cada coluna</h2>
        <div class="fila">{#each v.colunas as c, i (i)}{const campo = $derived(v.campos.find((x) => x.id === mapa[i]))}
          <button class={['sobe', { fora: !campo }]} style:--i={Math.min(i, 9)} onclick={(e) => (pop = { q: 'campo', i, de: origemDe(e) })} aria-label="{c.nome}: {campo?.nome ?? 'não vai entrar'}. Trocar">
            <span class="dela"><b>{c.nome}</b>{#each c.exemplos.slice(0, 3) as x, j (j)}<span class="corta">{x || ' '}</span>{/each}</span>
            <span class="vira"><Icone nome="baixo" />{campo?.nome ?? 'Não vai entrar'}</span>
          </button>{/each}</div>
        {#if faltam.length}<p class="falta" role="status">Ainda não achei {faltam.map((c) => c.nome.toLowerCase()).join(', ')}. Toque na coluna certa.</p>{/if}
        {#if mudou || (v.situacao === 'lida' && !faltam.length)}<button class="bt tinta" disabled={indo || faltam.length > 0} onclick={confere}>Conferir de novo com estas colunas</button>{/if}
      </section>
    {/if}
    {#if p.length && v.situacao !== 'lida'}
      <section class={['contas', { velho: mudou }]} aria-label="O que cada linha vira">
        <h2>{v.situacao === 'conferida' ? (novas ? `De ${v.total.toLocaleString('pt-BR')} linhas, ${novas.toLocaleString('pt-BR')} vão entrar` : 'Nada para entrar') : v.situacao === 'pronta' ? `${naFala(quantos(v.contas.entrou ?? 0, v.tipo))} ${v.contas.entrou === 1 ? 'entrou' : 'entraram'}` : 'Esta planilha foi desfeita'}</h2>
        <div class="barra" aria-hidden="true">{#each p as x (x.v)}<i class={PARTES[x.v].tom} style:flex-grow={x.n}></i>{/each}</div>
        <div class="linha quebra" role="group" aria-label="Mostrar linhas">{#each p as x (x.v)}<button class="pilula" aria-pressed={so === x.v} onclick={() => { so = x.v; abre = null; void buscaLinhas(null); }}><i class={PARTES[x.v].tom}></i>{dizParte(x.v, x.n)}</button>{/each}</div>
        {#if v.situacao === 'conferida' && v.contas.com_aviso}<p class="branco" role="status"><b>{dizEmBranco(v.contas.com_aviso)}</b> Para não perder, conserte na planilha e mande de novo.{#if so !== 'nova'} <button class="bt link" onclick={() => { so = 'nova'; abre = null; void buscaLinhas(null); }}>Ver quais</button>{/if}</p>{/if}
        {#if so === 'erro'}<p class="apoio">Conserte estas linhas na planilha e mande o arquivo de novo depois. Quem já entrou é reconhecido e não repete.</p>
        {:else if so === 'entrou' && v.contas.com_aviso}<p class="apoio">{plural(v.contas.com_aviso, 'linha entrou com um campo em branco', 'linhas entraram com algum campo em branco')}, porque o que estava escrito não serve.</p>{/if}
        <ol>{#each linhas as l (l.linha)}
          <li><button aria-expanded={abre === l.linha} disabled={!l.celulas} onclick={() => (abre = abre === l.linha ? null : l.linha)}><span class="n">linha {l.linha}</span><b class="corta">{l.nome ?? 'Sem nome'}</b><span class={['porque', { ruim: l.situacao === 'erro' }]}>{l.porque ?? ''}</span></button>
            {#if abre === l.linha && l.celulas}<dl class="surge">{#each v.colunas as c, i (i)}{#if l.celulas[i]}<div><dt>{c.nome}</dt><dd>{l.celulas[i]}</dd></div>{/if}{/each}</dl>{/if}</li>{/each}</ol>
        {#if mais}<button class="bt solto" onclick={() => buscaLinhas(mais)}>Ver mais linhas</button>{/if}
      </section>
    {/if}
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if v.situacao === 'conferida' && !mudou}
    <footer class="surge"><p class="cresce">{novas ? 'Nada entrou ainda.' : 'Todas as linhas já estavam aqui ou têm problema.'} {novas ? 'Depois de entrar, dá para desfazer tudo de uma vez.' : ''}</p><button class="bt tinta" disabled={indo || !novas} onclick={() => anda('confirmar', {})}>Trazer {naFala(quantos(novas, v.tipo))}</button></footer>
  {:else if v.situacao === 'pronta'}
    <footer><button class="bt" onclick={() => rota.vai(v!.tipo === 'pacientes' ? '/pacientes' : v!.tipo === 'agenda' ? '/agenda' : '/orcamentos')}>Ver {v.tipo === 'pacientes' ? `os ${pal.uns}` : v.tipo === 'agenda' ? 'a agenda' : 'nos orçamentos'}</button><span class="cresce"></span><button class="bt solto critico" onclick={(e) => (pop = { q: 'volta', de: origemDe(e) })}>Desfazer esta planilha</button></footer>
  {/if}
{:else if erro}<p class="erro" role="alert">{erro}</p>{/if}

{#if pop?.q === 'campo' && v}{const i = $derived(pop.i)}<PopCampo coluna={v.colunas[i]!} atual={mapa[i] ?? null} usados={mapa} campos={v.campos} de={pop.de} onfecha={() => (pop = null)} onescolhe={(c) => (mapa = troca(mapa, i, c))} />
{:else if pop && v}
  <Desfazer titulo="Desfazer esta planilha?" sub={v.arquivo} volta={[`Saem ${naFala(quantos(v.contas.entrou ?? 0, v.tipo))} que ninguém tocou desde então.`]} fica={['Quem já teve consulta, horário ou mudança continua, e aparece numa lista com o motivo.', 'O que já estava na clínica antes da planilha.']} pede="pin" acao="Desfazer a planilha" de={pop.de} onfecha={() => (pop = null)} onfaz={async (o) => { await pede('POST', `/importacoes/${id}/desfazer`, { versao: v!.versao, ...o }); void busca(); }} />
{/if}

<style>
  h2 {
    margin-bottom: 14px;
  }
  .colunas,
  .contas {
    margin-bottom: 34px;
  }
  .contas {
    transition: opacity 180ms;
  }
  .velho {
    opacity: 0.4;
  }
  .fila {
    display: flex;
    gap: 10px;
    margin: 0 -4px 14px;
    padding: 4px 4px 14px;
    overflow-x: auto;
  }
  .fila button {
    display: grid;
    grid-template-rows: 1fr auto;
    flex: 0 0 172px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
    overflow: hidden;
    transition: transform 220ms var(--curva), border-color 220ms;
  }
  .fila button:hover {
    transform: translateY(-3px);
    border-color: var(--linha-forte);
  }
  .dela {
    display: grid;
    gap: 4px;
    align-content: start;
    min-width: 0;
    padding: 12px 14px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .dela b {
    color: var(--tinta);
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .vira {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: var(--alvo);
    padding: 6px 14px;
    background: var(--suave);
    color: var(--link);
    font-weight: 600;
    font-size: 13px;
  }
  .fora .vira {
    background: var(--nevoa);
    color: var(--tinta-2);
    font-weight: 400;
  }
  .falta {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 14px;
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .barra {
    display: flex;
    gap: 2px;
    height: 14px;
    margin-bottom: 14px;
  }
  .barra i {
    min-width: 6px;
    border-radius: 3px;
    transition: flex-grow 520ms var(--curva);
  }
  i.feito {
    background: var(--feito);
  }
  i.atencao {
    background: var(--atencao);
  }
  i.critico {
    background: var(--critico);
  }
  i.neutro {
    background: var(--linha-forte);
  }
  .pilula {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .pilula i {
    width: 9px;
    height: 9px;
    border-radius: 3px;
  }
  .branco {
    margin-top: 12px;
    padding: 12px 16px;
    border-radius: var(--r);
    background: var(--atencao-suave);
  }
  .contas .apoio {
    margin-top: 12px;
  }
  ol {
    margin-top: 12px;
  }
  li {
    border-top: 1px solid var(--linha);
  }
  li button {
    display: grid;
    grid-template-columns: 84px minmax(0, 220px) minmax(0, 1fr);
    align-items: center;
    gap: 14px;
    width: 100%;
    min-height: 44px;
    padding: 8px 0;
  }
  .n {
    color: var(--tinta-3);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  li b {
    font-weight: 600;
  }
  .porque {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .ruim {
    color: var(--critico);
  }
  dl {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 26px;
    padding: 2px 0 16px 98px;
    font-size: 13px;
  }
  dt {
    color: var(--tinta-3);
    font-size: 12px;
  }
  dd {
    overflow-wrap: anywhere;
  }
  footer {
    position: sticky;
    bottom: calc(16px + var(--menu));
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding: 14px 16px 14px 20px;
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
    background: var(--folha, Canvas);
    box-shadow: var(--sombra);
  }
  footer .cresce {
    min-width: 160px;
  }
  .andando {
    max-width: 560px;
    margin: 8vh 0;
  }
  .andando strong {
    font-size: 64px;
    font-weight: 600;
    letter-spacing: -0.05em;
    line-height: 1.1;
    font-variant-numeric: tabular-nums;
  }
  .andando small {
    color: var(--tinta-3);
    font-size: 19px;
    letter-spacing: -0.02em;
  }
  .trilho {
    display: block;
    height: 8px;
    margin-top: 22px;
    border-radius: 4px;
    background: var(--linha);
    overflow: hidden;
  }
  .trilho i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: 0 0;
    transition: transform 900ms linear;
  }
  @media (max-width: 760px) {
    li button {
      grid-template-columns: 74px minmax(0, 1fr);
    }
    .porque {
      grid-column: 1 / -1;
    }
    .porque:empty {
      display: none;
    }
    dl {
      padding-left: 0;
    }
  }
</style>
