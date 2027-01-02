<script lang="ts">
  import { onDestroy } from 'svelte';
  import { naFala, pal } from '../areas/palavras.svelte';
  import { busca as q, ehErro, le, pede, recado } from '../nucleo/api';
  import { festa } from '../nucleo/avisos.svelte';
  import { guardaNoAparelho, pega } from '../nucleo/envio';
  import { rota } from '../nucleo/rota.svelte';
  import { lista, plural } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import Desfazer from '../pecas/Desfazer.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Perguntas from './Perguntas.svelte';
  import PopCampo from './PopCampo.svelte';
  import { A_VISTA, abasFora, andando, deFora, dizAbas, dizAlergia, FORA, naFicha, SE_JUNTAM, vazia, vira, dizFora, dizParaConferir, dizParte, eOutra, GUARDAR, mesmas, PARTES, partes, quantos, respondeu, semResposta, troca, type Importacao, type Linha, type Resposta, type SituacaoLinha } from './regra';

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
  const DITAS_DE_COLUNA = ['cadastro', 'saude', GUARDAR, FORA];
  let t: ReturnType<typeof setTimeout> | undefined;
  let vivo = true;
  onDestroy(() => {
    vivo = false;
    clearTimeout(t);
  });
  const mudou = $derived(Boolean(v && mapa.some((c, i) => c !== v!.colunas[i]!.campo)));
  const faltam = $derived((v?.campos ?? []).filter((c) => c.obrigatorio && !mapa.includes(c.id)));
  /** Colunas que ninguém reconheceu e que ainda esperam resposta. */
  const calada = $derived(v ? semResposta(v.colunas, mapa) : []);
  function diz(i: number, campo: string): void {
    mapa = troca(mapa, i, campo, v!.tipo === 'pacientes' ? [...SE_JUNTAM, ...DITAS_DE_COLUNA] : DITAS_DE_COLUNA);
    // A última resposta já confere de novo: a pessoa não procura outro botão.
    if (!semResposta(v!.colunas, mapa).length && !faltam.length) void confere();
  }
  function guardaTodas(): void {
    mapa = mapa.map((c, i) => (calada.includes(i) ? GUARDAR : c));
    if (!faltam.length) void confere();
  }
  const novas = $derived(v?.contas.nova ?? 0);
  const p = $derived(v ? partes(v) : []);
  /** Quem tem o nome de uma ficha que já existe. Nada entra antes de a pessoa dizer quem é quem. */
  let duvidas = $state.raw<Linha[]>([]);
  let duvidaMais = $state<number | null>(null);
  let resposta = $state.raw<Resposta>({ todas: null, uma: {} });
  const mesmoNome = $derived(v?.situacao === 'conferida' ? (v.contas.mesmo_nome ?? 0) : 0);
  /** As que vão entrar de verdade: quem foi dito a mesma pessoa já sai da conta. */
  const vao = $derived(novas - (mesmoNome ? mesmas(resposta, mesmoNome) : 0));
  /** As de quem já tem ficha e trazem algo que ela não tem. */
  const completam = $derived(v?.contas.completa ?? 0);
  const soltas = $derived(v ? deFora(v) : []);
  const juntas = $derived(v ? naFicha(v) : []);
  const falta = $derived(mesmoNome > 0 && !respondeu(resposta, mesmoNome));
  async function buscaDuvidas(): Promise<void> {
    const r = await le<{ itens: Linha[]; cursor: number | null }>(`/importacoes/${id}/linhas${q({ situacao: 'mesmo_nome', cursor: duvidaMais })}`);
    duvidas = [...duvidas, ...r.itens];
    duvidaMais = r.cursor;
  }
  async function traz(): Promise<void> {
    if (!mesmoNome) return anda('confirmar', {});
    const excecao = Object.values(resposta.uma).some((x) => x !== resposta.todas);
    if (!excecao) return anda('confirmar', { outras: resposta.todas });
    try {
      // Com exceção, vai a lista: as que ainda não estão na tela seguem a resposta geral.
      while (duvidaMais) await buscaDuvidas();
    } catch (e) {
      return void (erro = recado(e));
    }
    return anda('confirmar', { outras: duvidas.filter((l) => eOutra(resposta, l.linha)).map((l) => l.linha) });
  }
  let baixando = $state(false);
  async function baixaFora(): Promise<void> {
    if (baixando) return;
    baixando = true;
    try {
      const { blob, nome } = await pega(`/importacoes/${id}/fora`);
      guardaNoAparelho(blob, nome || 'ficou-de-fora.csv');
    } catch (e) {
      erro = recado(e);
    }
    baixando = false;
  }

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
      so = (['erro', 'ficou', 'nova', 'completa', 'entrou', 'completou', 'voltou', 'repete'] as const).find((s) => n.contas[s]) ?? '';
      void buscaLinhas(null);
      duvidas = [];
      duvidaMais = null;
      resposta = { todas: null, uma: {} };
      if (n.situacao === 'conferida' && n.contas.mesmo_nome) void buscaDuvidas().catch((e: unknown) => (erro = recado(e)));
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
    {#if (v.situacao === 'lida' || v.situacao === 'conferida') && v.colunas.some((c) => c.pergunta)}<Perguntas colunas={v.colunas} {mapa} tipo={v.tipo} ondiz={diz} onguarda={guardaTodas} />{/if}
    {#if v.situacao === 'lida' || v.situacao === 'conferida'}
      <section class="colunas" aria-label="O que entendi de cada coluna">
        <h2>O que entendi de cada coluna</h2>
        <div class="fila">{#each v.colunas as c, i (i)}{const campo = $derived(v.campos.find((x) => x.id === mapa[i]))}
          {#if !vazia(c)}<button class={['sobe', { fora: !campo }]} style:--i={Math.min(i, 9)} onclick={(e) => (pop = { q: 'campo', i, de: origemDe(e) })} aria-label="{c.nome}: {vira(mapa[i] ?? null, v.campos, v.tipo)}. Trocar">
            <span class="dela"><b>{c.nome}</b>{#if c.fechada}<span>Só quem vê prontuário lê</span>{:else}{#each c.exemplos.slice(0, 3) as x, j (j)}<span class="corta">{x || ' '}</span>{/each}{/if}</span>
            <span class="vira"><Icone nome="baixo" />{vira(mapa[i] ?? null, v.campos, v.tipo)}</span>
          </button>{/if}{/each}</div>
        {#if faltam.length}<p class="falta" role="status">Ainda não achei {faltam.map((c) => c.nome.toLowerCase()).join(', ')}. Toque na coluna certa.</p>{/if}
        {#if mudou || (v.situacao === 'lida' && !faltam.length)}<button class="bt tinta" disabled={indo || faltam.length > 0} onclick={confere}>Conferir de novo com estas colunas</button>{/if}
      </section>
    {/if}
    {#if v.situacao !== 'desfeita' && (abasFora(v).length || dizAbas(v))}
      <section class="abas" aria-label="As abas da planilha">{#if dizAbas(v)}<p>{dizAbas(v)}</p>{/if}{#if abasFora(v).length > A_VISTA}<details class="branco"><summary><b>{abasFora(v).length.toLocaleString('pt-BR')} abas {v.situacao === 'pronta' ? 'ficaram' : 'ficam'} de fora.</b> Ver quais e por quê</summary>{#each abasFora(v) as a, i (i)}<p><b>{a.nome}.</b> {a.fora}</p>{/each}</details>{:else}{#each abasFora(v) as a, i (i)}<p class="branco"><b>A aba {a.nome} {v.situacao === 'pronta' ? 'ficou' : 'fica'} de fora.</b> {a.fora}</p>{/each}{/if}</section>
    {/if}
    {#if v.acima?.linhas && v.situacao !== 'desfeita'}<p class="apoio acima"><b>Acima das colunas</b> {v.acima.textos.length ? `estava escrito ${lista(v.acima.textos.map((t) => `“${t}”`))}` : `há ${plural(v.acima.linhas, 'linha escrita', 'linhas escritas')}`}. Não é de {pal.um} nenhum e fica só aqui.</p>{/if}
    {#if mesmoNome && !mudou}
      <section class="duvidas sobe" aria-label="Podem ser a mesma pessoa">
        <h2>{mesmoNome === 1 ? '1 linha pode ser de quem já está aqui ou em outra linha' : `${mesmoNome.toLocaleString('pt-BR')} linhas podem ser de quem já está aqui ou em outra linha`}</h2>
        <p class="apoio">Diga quem é quem. A mesma pessoa fica com uma ficha só, que ganha o que não tinha. Outra pessoa ganha a própria ficha.</p>
        {#if mesmoNome > 1}<div class="linha quebra" role="group" aria-label="Responder por todas"><button class="pilula" aria-pressed={resposta.todas === false} onclick={() => (resposta = { todas: false, uma: {} })}>São as mesmas pessoas</button><button class="pilula" aria-pressed={resposta.todas === true} onclick={() => (resposta = { todas: true, uma: {} })}>São outras pessoas</button></div>{/if}
        <ol>{#each duvidas as l (l.linha)}{const o = $derived(eOutra(resposta, l.linha))}
          <li class="quem"><span class="n">{l.onde ?? `linha ${l.linha}`}</span><span><b>{l.nome}</b><small>{l.porque}</small></span>
            <span class="linha" role="radiogroup" aria-label="{l.nome}, linha {l.linha}">{#each [[false, 'É a mesma'], [true, 'É outra']] as const as [x, t] (t)}<button class="pilula" role="radio" aria-checked={o === x} onclick={() => (resposta = { ...resposta, uma: { ...resposta.uma, [l.linha]: x } })}>{t}</button>{/each}</span></li>{/each}</ol>
        {#if duvidaMais}<button class="bt solto" onclick={() => buscaDuvidas().catch((e: unknown) => (erro = recado(e)))}>Ver mais</button>{/if}
      </section>
    {/if}
    {#if p.length && v.situacao !== 'lida'}
      <section class={['contas', { velho: mudou }]} aria-label="O que cada linha vira">
        <h2>{v.situacao === 'conferida' ? (vao ? `De ${v.total.toLocaleString('pt-BR')} linhas, ${vao.toLocaleString('pt-BR')} ${vao === 1 ? 'vai' : 'vão'} entrar` : completam ? dizParte('completa', completam) : 'Nada para entrar') : v.situacao === 'pronta' ? v.contas.entrou || !v.contas.completou ? `${naFala(quantos(v.contas.entrou ?? 0, v.tipo))} ${v.contas.entrou === 1 ? 'entrou' : 'entraram'}` : dizParte('completou', v.contas.completou) : 'Esta planilha foi desfeita'}</h2>
        <div class="barra" aria-hidden="true">{#each p as x (x.v)}<i class={PARTES[x.v].tom} style:flex-grow={x.n}></i>{/each}</div>
        <div class="linha quebra" role="group" aria-label="Mostrar linhas">{#each p as x (x.v)}<button class="pilula" aria-pressed={so === x.v} onclick={() => { so = x.v; abre = null; void buscaLinhas(null); }}><i class={PARTES[x.v].tom}></i>{dizParte(x.v, x.v === 'nova' ? vao : x.n)}</button>{/each}</div>
        {#if v.com_alergia && v.situacao !== 'desfeita'}<p class="branco" role="status"><b>{dizAlergia(v.com_alergia, v.situacao === 'pronta')}</b></p>{/if}
        {#if juntas.length && v.situacao !== 'desfeita'}<p class="apoio"><b>Nada se perde.</b> {lista(juntas)} {juntas.length === 1 ? 'não tem campo aqui e' : 'não têm campo aqui e'} {v.situacao === 'pronta' ? (juntas.length === 1 ? 'está' : 'estão') : juntas.length === 1 ? 'vai' : 'vão'} na ficha, do jeito que {juntas.length === 1 ? 'estava' : 'estavam'}, em Trouxe do outro sistema. A recepção só lê o que se prova do cadastro, como bairro e profissão; o resto só abre para quem vê prontuário.</p>{/if}
        {#if soltas.length && v.situacao !== 'desfeita'}<p class="apoio"><b>{v.situacao === 'pronta' ? (soltas.length === 1 ? 'Não entrou a coluna' : 'Não entraram as colunas') : soltas.length === 1 ? 'Não vai entrar a coluna' : 'Não vão entrar as colunas'}</b> {lista(soltas)}.{v.situacao === 'pronta' ? ' Continua no seu arquivo.' : ''}</p>{/if}
        {#if v.situacao === 'conferida' && v.contas.com_aviso}<p class="branco" role="status"><b>{dizParaConferir(v.contas.com_aviso)}</b> O que estava escrito vai para a ficha.{#if so !== 'nova'} <button class="bt link" onclick={() => { so = 'nova'; abre = null; void buscaLinhas(null); }}>Ver quais</button>{/if}</p>{/if}
        {#if dizFora(v) && v.situacao !== 'desfeita'}<div class="fora-daqui"><p class="cresce">{#if v.situacao === 'pronta'}<b>{dizFora(v)}</b>{' '}{/if}Baixe só o que ficou de fora, com o motivo ao lado. Conserte nele mesmo e mande de novo: quem já entrou não repete.</p><button class="bt" disabled={baixando} onclick={baixaFora}>Baixar estas linhas</button></div>{/if}
        {#if so === 'entrou' && v.contas.com_aviso}<p class="apoio">{plural(v.contas.com_aviso, 'linha entrou com um dado para conferir', 'linhas entraram com um dado para conferir')}. O motivo está ao lado do nome.</p>{/if}
        <ol>{#each linhas as l (l.linha)}
          <li><button aria-expanded={abre === l.linha} disabled={!l.celulas} onclick={() => (abre = abre === l.linha ? null : l.linha)}><span class="n">{l.onde ?? `linha ${l.linha}`}</span><b class="corta">{l.nome ?? 'Sem nome'}</b><span class={['porque', { ruim: l.situacao === 'erro' }]}>{l.porque ?? ''}</span></button>
            {#if abre === l.linha && l.celulas}<dl class="surge">{#each v.colunas as c, i (i)}{#if l.celulas[i]}<div><dt>{c.nome}</dt><dd>{l.celulas[i]}</dd></div>{/if}{/each}</dl>{/if}</li>{/each}</ol>
        {#if mais}<button class="bt solto" onclick={() => buscaLinhas(mais)}>Ver mais linhas</button>{/if}
      </section>
    {/if}
  {/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if v.situacao === 'conferida' && calada.length}
    <footer class="surge"><p class="cresce">{calada.length === 1 ? 'Falta dizer o que é uma coluna.' : `Falta dizer o que são ${calada.length} colunas.`}</p></footer>
  {:else if v.situacao === 'conferida' && !mudou}
    <footer class="surge"><p class="cresce">{falta ? 'Falta dizer quem é a mesma pessoa.' : vao || completam || mesmoNome ? 'Nada entrou ainda.' : 'Todas as linhas já estavam aqui ou têm problema.'} {vao || completam ? 'Depois de entrar, dá para desfazer tudo de uma vez.' : ''}</p><button class="bt tinta" disabled={indo || falta || !(vao || completam || mesmoNome)} onclick={traz}>{vao ? `Trazer ${naFala(quantos(vao, v.tipo))}` : 'Completar as fichas'}</button></footer>
  {:else if v.situacao === 'pronta'}
    <footer><button class="bt" onclick={() => rota.vai(v!.tipo === 'pacientes' ? '/pacientes' : v!.tipo === 'agenda' ? '/agenda' : '/orcamentos')}>Ver {v.tipo === 'pacientes' ? `os ${pal.uns}` : v.tipo === 'agenda' ? 'a agenda' : 'nos orçamentos'}</button><span class="cresce"></span><button class="bt solto critico" onclick={(e) => (pop = { q: 'volta', de: origemDe(e) })}>Desfazer esta planilha</button></footer>
  {/if}
{:else if erro}<p class="erro" role="alert">{erro}</p>{/if}

{#if pop?.q === 'campo' && v}{const i = $derived(pop.i)}<PopCampo coluna={v.colunas[i]!} atual={mapa[i] ?? null} usados={mapa.filter((c) => c === null || !SE_JUNTAM.includes(c))} campos={v.campos} de={pop.de} tipo={v.tipo === 'procedimentos' ? undefined : v.tipo} nada={v.tipo === 'procedimentos' ? undefined : 'Ir para a ficha como está'} fora={v.tipo === 'procedimentos' ? undefined : FORA} onfecha={() => (pop = null)} onescolhe={(c) => (mapa = troca(mapa, i, c, v!.tipo === 'pacientes' ? [...SE_JUNTAM, ...DITAS_DE_COLUNA] : DITAS_DE_COLUNA))} />
{:else if pop && v}
  <Desfazer titulo="Desfazer esta planilha?" sub={v.arquivo} volta={[`Saem ${naFala(quantos(v.contas.entrou ?? 0, v.tipo))} que ninguém tocou desde então.`, ...(v.contas.completou ? ['Sai também o que a planilha acrescentou a quem já tinha ficha.'] : [])]} fica={['Quem já teve consulta, horário ou mudança continua, e aparece numa lista com o motivo.', 'O que já estava na clínica antes da planilha.']} pede="pin" acao="Desfazer a planilha" de={pop.de} onfecha={() => (pop = null)} onfaz={async (o) => { await pede('POST', `/importacoes/${id}/desfazer`, { versao: v!.versao, ...o }); void busca(); }} />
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
  .fora-daqui {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 16px;
    margin-top: 12px;
    padding: 12px 16px;
    border: 1px solid var(--linha);
    border-radius: var(--r);
  }
  .fora-daqui .cresce {
    min-width: 220px;
  }
  .duvidas,
  .abas {
    margin-bottom: 34px;
  }
  .acima {
    margin: -20px 0 34px;
  }
  details p {
    margin-top: 8px;
  }
  summary {
    cursor: pointer;
  }
  .duvidas .apoio {
    margin: -8px 0 12px;
  }
  .quem {
    display: grid;
    grid-template-columns: 84px minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px 14px;
    padding: 10px 0;
  }
  .quem small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  ol {
    margin-top: 12px;
  }
  li {
    border-top: 1px solid var(--linha);
  }
  li > button {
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
    li > button {
      grid-template-columns: 74px minmax(0, 1fr);
    }
    .porque {
      grid-column: 1 / -1;
    }
    .quem {
      grid-template-columns: minmax(0, 1fr);
    }
    .porque:empty {
      display: none;
    }
    dl {
      padding-left: 0;
    }
  }
</style>
