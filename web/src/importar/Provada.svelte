<script lang="ts">
  import { le, pede, recado } from '../nucleo/api';
  import { sessao } from '../nucleo/sessao.svelte';
  import { liga } from '../nucleo/rota.svelte';
  import type { Id } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import VerPapel from '../papel/VerPapel.svelte';
  import { dizProva, dizValores, fechou, mil, quantas, type Prova, type Sorteada } from './mudanca';

  /**
   * A prova. De um lado o que veio, do outro o que está aqui, e dez pessoas sorteadas para quem conhece os pacientes
   * olhar com os próprios olhos.
   */
  const { id, onparte }: { id: Id; onparte: (parte: Id, de: Origem) => void } = $props();
  let p = $state.raw<Prova | null>(null);
  let am = $state.raw<Sorteada[]>([]);
  let vez = $state(0);
  let erro = $state('');
  let papel = $state.raw<Origem | null>(null);
  let nota = $state('');
  let indo = $state(false);
  const s = $derived(am[vez]);
  const veio = $derived(p?.partes.reduce((n, x) => n + x.veio, 0) ?? 0);
  const fora = $derived(p?.partes.reduce((n, x) => n + x.fora, 0) ?? 0);
  const respondidas = $derived(am.filter((x) => x.resposta).length);
  const TEM: Record<string, string> = { alergias: 'alergias', remedios: 'remedios', evolucoes: 'evolucoes', agenda: 'agenda', financeiro: 'financeiro', arquivos: 'arquivos' };
  async function busca(): Promise<void> {
    try {
      const [a, b] = await Promise.all([le<Prova>(`/mudancas/${id}/prova`), le<{ itens: Sorteada[] }>(`/mudancas/${id}/amostra`)]);
      p = a;
      am = b.itens;
      vez = Math.max(0, am.findIndex((x) => !x.resposta));
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  void busca();
  async function responde(resposta: 'certo' | 'errado' | null): Promise<void> {
    if (!s || indo) return;
    const n = s.n;
    indo = true;
    try {
      await pede('POST', `/mudancas/${id}/amostra`, { n, resposta, nota: resposta === 'errado' ? nota : null }, { repete: true });
      am = am.map((x) => (x.n === n ? { ...x, resposta, nota: resposta === 'errado' ? nota : null } : x));
      nota = '';
      const falta = am.findIndex((x) => !x.resposta);
      if (resposta && falta >= 0) vez = falta;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
</script>

{#if p}
  <section class="alto sobe">
    <div class="cresce"><h2>{fechou(p) ? 'O que entrou é igual ao que veio' : 'Uma parte não ficou igual ao arquivo'}</h2>
      <p class="apoio">Cada linha foi aberta de novo depois de guardada e comparada com o arquivo. De {mil(veio)}, {fora ? `${mil(fora)} ${fora === 1 ? 'ficou' : 'ficaram'} de fora, com o motivo` : 'nenhuma ficou de fora'}.</p></div>
    <button class="bt" onclick={(e) => (papel = origemDe(e))}>Prova no papel</button>
  </section>
  <ul class="provas">
    {#each p.partes as x, i (x.id)}
      {const certo = $derived(x.veio ? (x.veio - x.fora) / x.veio : 1)}
      <li class="sobe" style:--i={Math.min(i, 8)}><button onclick={(e) => onparte(x.id, origemDe(e))}>
        <span class="nome"><b>{x.nome}</b><small class="corta">{x.arquivo}{x.folha && x.folha !== 'agenda' ? `, ${x.folha}` : ''}</small></span>
        <span class="barra" aria-hidden="true"><i style:transform="scaleX({certo})"></i></span>
        <span class="diz"><span>Vieram {mil(x.veio)}. {dizProva(x)}.</span>{#if dizValores(x)}<span>{dizValores(x)}</span>{/if}{#each (x.motivos ?? []).slice(0, 3) as m (m.porque)}<small>{mil(m.quantas)}: {m.porque}</small>{/each}</span>
        <span class={['etiqueta', !x.bate ? 'critico' : x.fora && !x.entrou && !x.ja && !x.completou ? 'atencao' : 'feito']}>{!x.bate ? 'não bate' : x.entrou || x.completou ? 'conferido' : x.fora && !x.ja ? 'ficou de fora' : 'sem novidade'}</span>
      </button></li>
    {/each}
  </ul>
  {#if p.quantos_recusados}<details><summary>{p.quantos_recusados === 1 ? '1 arquivo não entrou' : `${mil(p.quantos_recusados)} arquivos não entraram`}</summary><ul>{#each p.recusados as r (r.caminho)}<li><b>{r.caminho}</b><small>{r.porque}</small></li>{/each}</ul></details>{/if}

  {#if s}
    <section class="bandeja amostra" aria-label="Conferência por amostra">
      <header><h2>Confira com os seus olhos</h2><span class="cresce"></span><span>{respondidas} de {am.length}</span></header>
      <div class="miolo">
        <div class="linha larga">
          <div class="cresce"><h3>{s.nome}</h3><p class="apoio">{Object.entries(s.numeros).filter(([k]) => TEM[k]).map(([k, n]) => quantas(n, k)).join(', ') || 'Só o cadastro'}</p></div>
          <button class="bt so solto" aria-label="Pessoa anterior" disabled={!vez} onclick={() => vez--}><Icone nome="esq" /></button><button class="bt so solto" aria-label="Próxima pessoa" disabled={vez >= am.length - 1} onclick={() => vez++}><Icone nome="dir" /></button>
        </div>
        {#key s.n}<table class="surge"><thead><tr><th>Coluna</th><th>No arquivo antigo</th><th>Na ficha daqui</th></tr></thead><tbody>
          {#each s.linhas as l, i (i)}<tr class={{ difere: !l.igual }}><td>{l.coluna}</td><td>{l.antes}</td><td>{#if l.depois}{l.depois}{#if l.onde !== 'campo'}<small>{l.onde === 'evolucao' ? 'na linha do tempo' : 'numa anotação'}</small>{/if}{:else}<em>não achei</em>{/if}</td></tr>{/each}
        </tbody></table>{/key}
        {#if s.paciente_id}<a class="bt link" href="/pacientes/{s.paciente_id}" {@attach liga}>Abrir a ficha</a>{/if}
        {#if s.resposta === 'errado' && s.nota}<p class="apoio">Você anotou: {s.nota}</p>{/if}
        <div class="linha quebra responde">
          <input class="entrada cresce" placeholder="Se algo estiver errado, o quê?" aria-label="O que está errado" maxlength="500" bind:value={nota} />
          <button class="bt" aria-pressed={s.resposta === 'errado'} disabled={indo} onclick={() => responde('errado')}>Tem erro</button>
          <button class={['bt', { tinta: s.resposta !== 'errado' }]} aria-pressed={s.resposta === 'certo'} disabled={indo} onclick={() => responde('certo')}>{s.resposta === 'certo' ? 'Está certo, conferido' : 'Está certo'}</button>
        </div>
      </div>
    </section>
    {#if !sessao.pode('VerProntuario')}<p class="miudo">O texto das evoluções só aparece para quem abre prontuário. Aqui você confere o cadastro e as quantidades.</p>{/if}
  {/if}
{:else if !erro}<Osso n={5} />{/if}
{#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
{#if papel}<VerPapel titulo="Prova da mudança" sub="O que veio, o que entrou e o que ficou de fora, com o motivo." folhas={[{ nome: 'Prova', caminho: `/mudancas/${id}/prova/papel` }]} de={papel} onfecha={() => (papel = null)} />{/if}

<style>
  .alto {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 12px;
  }
  .alto h2 {
    font-size: 22px;
    letter-spacing: -0.028em;
    text-wrap: balance;
  }
  .alto p {
    margin-top: 5px;
  }
  .alto .cresce {
    min-width: 220px;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .provas {
    border-top: 1px solid var(--linha);
  }
  .provas button {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 110px auto;
    align-items: center;
    gap: 5px 16px;
    width: 100%;
    padding: 12px 6px;
    border-bottom: 1px solid var(--linha);
    transition: background-color 140ms;
  }
  .provas button:hover {
    background: var(--nevoa);
  }
  .nome b {
    display: block;
  }
  .barra {
    height: 6px;
    border-radius: 3px;
    background: var(--atencao-suave);
    overflow: hidden;
  }
  .barra i {
    display: block;
    height: 100%;
    background: var(--cor);
    transform-origin: 0 0;
    animation: enche 900ms var(--curva) 200ms backwards;
  }
  @keyframes enche {
    from {
      transform: scaleX(0);
    }
  }
  .diz {
    grid-column: 1 / -1;
    grid-row: 2;
  }
  .diz > span {
    display: block;
  }
  details {
    padding: 4px 6px;
  }
  summary {
    min-height: var(--alvo);
    align-content: center;
    cursor: pointer;
    font-weight: 550;
  }
  details li {
    padding: 8px 0;
    border-top: 1px solid var(--linha);
    overflow-wrap: anywhere;
  }
  .amostra h2 {
    color: var(--tinta);
    font-size: 13.5px;
  }
  h3 {
    font-size: 17px;
    letter-spacing: -0.02em;
  }
  table {
    width: 100%;
    margin: 12px 0;
    border-collapse: collapse;
    table-layout: fixed;
  }
  th {
    padding: 6px 10px 6px 0;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 500;
    text-align: left;
  }
  td {
    padding: 8px 10px 8px 0;
    border-top: 1px solid var(--linha);
    overflow-wrap: anywhere;
    vertical-align: top;
    white-space: pre-line;
  }
  td:first-child {
    color: var(--tinta-2);
  }
  .difere td + td {
    background: var(--atencao-suave);
    box-shadow: -8px 0 0 var(--atencao-suave);
  }
  em {
    color: var(--atencao);
    font-style: normal;
  }
  .responde {
    margin-top: 6px;
  }
  .responde input {
    min-width: 200px;
  }
  @media (max-width: 760px) {
    .provas button {
      grid-template-columns: minmax(0, 1fr) auto;
    }
    .barra {
      grid-column: 1 / -1;
      grid-row: 2;
    }
    .diz {
      grid-row: 3;
    }
    .responde input {
      flex: 1 1 100%;
    }
    /* No celular, cada coluna vira um bloco: o antigo em cima, a ficha embaixo. */
    thead {
      display: none;
    }
    tr,
    td {
      display: block;
    }
    td {
      padding: 2px 0;
      border: 0;
    }
    tr {
      padding: 8px 0;
      border-top: 1px solid var(--linha);
    }
    .difere td + td {
      box-shadow: none;
    }
    td + td::before {
      content: 'Antes: ';
      color: var(--tinta-3);
      font-size: 12.5px;
    }
    td + td + td::before {
      content: 'Aqui: ';
    }
  }
</style>
