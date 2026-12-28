<script lang="ts">
  import { flip } from 'svelte/animate';
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { aoVivo, sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, diaCurto, horaDe, partes, somaDias } from '../../nucleo/tempo';
  import { primeiro } from '../../nucleo/texto';
  import type { Id } from '../../nucleo/tipos';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import { escreve } from '../numero';
  import { pal } from '../palavras.svelte';
  import { andamento, dizDias, dizItem, leItem, semana, type Item, type Modelo, type Pergunta, type Programa, type Registro } from './regra';
  import { emCasa } from './profissoes';

  /**
   * O que acontece entre um encontro e outro. A semana inteira numa grade, cheia até onde a pessoa fez, com a dor ou o humor dentro.
   * Montar é escrever uma linha por item: a Silvea separa quantas, quando e o que perguntar, à vista, e nada vai sem o botão.
   */
  interface Props { paciente: Id; nome: string; leitura: boolean; onmudou?: () => void }
  const { paciente, nome, leitura, onmudou }: Props = $props();
  const jeito = $derived(emCasa(sessao.areas));
  /** Quem marca: a pessoa, ou o tutor quando o paciente é o animal. */
  const quem = $derived(pal.bicho ? 'quem cuida' : primeiro(nome));
  let l = $state.raw<Programa[] | null>(null);
  let regs = $state.raw<Registro[]>([]);
  let modelos = $state.raw<Modelo[] | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let linha = $state('');
  let pop = $state.raw<{ de: Origem } | null>(null);
  let antigos = $state(false);
  type Rascunho = { id: Id; versao: number | null; nome: string; de: string | null; ate: string | null; itens: Item[]; recado: string };
  let r = $state<Rascunho | null>(null);
  let mexe = $state('');
  let campo = $state<HTMLInputElement>();
  const p = $derived(l?.find((x) => x.situacao === 'andando'));
  const foram = $derived((l ?? []).filter((x) => x.id !== p?.id));
  const DIAS = $derived(Array.from({ length: 7 }, (_, i) => somaDias(sessao.hoje, i - 6)));
  const grade = $derived(p ? semana(p, regs, DIAS) : []);
  const escritos = $derived(regs.filter((x) => x.texto).slice(0, 6));
  const pode = $derived(!leitura && sessao.pode('EditarProntuario'));

  async function busca(): Promise<void> {
    try {
      const x = (await le<{ itens: Programa[] }>(`/pacientes/${paciente}/para-casa`)).itens;
      const a = x.find((y) => y.situacao === 'andando');
      regs = a ? (await le<{ itens: Registro[] }>(`/para-casa/${a.id}/registros`)).itens : [];
      l = x;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  void busca();
  $effect(() => aoVivo.ouve('mudou', (d) => { const x = d as { tipo: string; id: string }; if (x.tipo === 'para_casa' && x.id === paciente) void busca(); }));

  function comeca(x?: Programa, m?: Modelo): void {
    const de = x ?? m;
    erro = '';
    r = {
      id: x?.id ?? uuid7(), versao: x?.versao ?? null, nome: de?.nome ?? jeito.nome, de: x?.de ?? null, ate: x?.ate ?? somaDias(sessao.hoje, 28),
      itens: (de?.itens ?? []).map((i) => ({ ...i, id: x ? i.id : uuid7() })), recado: de?.recado ?? '',
    };
    if (!modelos) void le<{ itens: Modelo[] }>(`/para-casa/modelos${sessao.areas.length === 1 ? `?area=${sessao.areas[0]}` : ''}`).then((x) => (modelos = x.itens), () => (modelos = []));
    setTimeout(() => campo?.focus(), 60);
  }
  function poe(t: string): void {
    const i = leItem(t);
    if (!r || i.nome.length < 2) return;
    r.itens.push({ ...i, id: uuid7() });
    linha = '';
    campo?.focus();
  }
  async function faz(f: () => Promise<Programa>, diz: string): Promise<boolean> {
    indo = true;
    erro = '';
    try {
      const x = await f();
      l = [x, ...(l ?? []).filter((y) => y.id !== x.id)];
      avisos.mostra(diz);
      onmudou?.();
      void busca();
      return true;
    } catch (e) {
      erro = recado(e);
      return false;
    } finally {
      indo = false;
    }
  }
  async function guarda(): Promise<void> {
    if (linha.trim()) poe(linha);
    const x = r!;
    const corpo = { nome: x.nome.trim(), ...(x.de && { de: x.de }), ate: x.ate, recado: x.recado.trim() || null, itens: x.itens.map(({ desde: _, ...i }) => i) };
    const foi = await faz(() => (x.versao === null ? pede<Programa>('POST', `/pacientes/${paciente}/para-casa`, { id: x.id, ...corpo }, { repete: true }) : pede<Programa>('PUT', `/para-casa/${x.id}`, { versao: x.versao, ...corpo })), `${x.nome.trim()}: guardado`);
    if (foi) r = null;
  }
  async function viraModelo(): Promise<void> {
    if (indo) return;
    indo = true;
    try {
      await pede('POST', '/para-casa/modelos', { id: uuid7(), area: sessao.areas.length === 1 ? sessao.areas[0] : null, nome: r!.nome.trim(), itens: r!.itens.map(({ desde: _, ...i }) => i), recado: r!.recado.trim() || null }, { repete: true });
      modelos = null;
      avisos.mostra(`${r!.nome.trim()} virou modelo da clínica`);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const PERGUNTAS: [Pergunta, string][] = [[null, 'Nada'], ['dor', 'Dor, de 0 a 10'], ['humor', 'Humor, de 0 a 10'], ['livre', 'Uma frase']];
  const D = ['D', 'S', 'T', 'Q', 'Q', 'S', 'S'];
  const PRAZOS: [string, number | null][] = [['1 semana', 7], ['2 semanas', 14], ['4 semanas', 28], ['Sem fim', null]];
  const vira = (i: Item, d: number): void => {
    const t = i.dias.length ? i.dias : [0, 1, 2, 3, 4, 5, 6];
    const n = t.includes(d) ? t.filter((x) => x !== d) : [...t, d].sort((a, b) => a - b);
    i.dias = n.length === 7 || !n.length ? [] : n;
  };
</script>

{#if erro && !l}<p class="erro" role="alert">{erro}</p><button class="bt" onclick={busca}>Tentar de novo</button>
{:else if !l}<Osso n={5} alto={40} />
{:else if r}
  <form class="pilha monta" onsubmit={(e) => { e.preventDefault(); if (linha.trim()) poe(linha); else if (r!.itens.length) void guarda(); }}>
    <div class="linha larga quebra"><input class="titulo" aria-label="Nome" maxlength="80" required bind:value={r.nome} /><button type="button" class="bt solto" onclick={() => (r = null)}>Desistir</button></div>
    <div class="uma"><input bind:this={campo} bind:value={linha} data-foco aria-label="Escreva um item por linha" maxlength="300" autocomplete="off" placeholder={jeito.prontos[0] ?? 'Caminhar 20 min, seg qua e sex'} /><button class="bt" disabled={linha.trim().length < 2}>Pôr</button></div>
    {#if linha.trim().length > 3}{const i = $derived(leItem(linha))}<p class="leu surge" aria-live="polite"><b>{i.nome}</b> {dizItem(i)}{i.pergunta === 'dor' ? ', e pergunta a dor' : i.pergunta === 'humor' ? ', e pergunta o humor' : ''}</p>{/if}
    <ol class="itens">
      {#each r.itens as i, k (i.id)}
        <li class="sobe" animate:flip={{ duration: 220 }}>
          <button type="button" class="abre" aria-expanded={mexe === i.id} onclick={() => (mexe = mexe === i.id ? '' : i.id)}><b>{i.nome}</b><span>{dizItem(i)}{i.pergunta ? `, ${{ dor: 'pergunta a dor', humor: 'pergunta o humor', livre: 'pede uma frase' }[i.pergunta]}` : ''}</span>{#if i.como}<small>{i.como}</small>{/if}</button>
          <button type="button" class="bt solto" aria-label="Tirar {i.nome}" onclick={() => r!.itens.splice(k, 1)}>Tirar</button>
          {#if mexe === i.id}
            <div class="ajusta surge">
              <label class="campo"><span>O quê</span><input class="entrada" maxlength="120" bind:value={i.nome} /></label>
              <label class="campo"><span>Quantas</span><input class="entrada" maxlength="60" value={i.quantas ?? ''} oninput={(e) => (i.quantas = e.currentTarget.value || null)} placeholder={jeito.exemplo.quantas} /></label>
              <label class="campo todo"><span>Como fazer</span><textarea class="entrada" rows="2" maxlength="600" value={i.como ?? ''} oninput={(e) => (i.como = e.currentTarget.value || null)}></textarea></label>
              <div class="campo"><span>Dias</span><div class="dias">{#each D as d, n (n)}<button type="button" aria-label={dizDias([n])} aria-pressed={!i.dias.length || i.dias.includes(n)} onclick={() => vira(i, n)}>{d}</button>{/each}</div></div>
              <div class="campo"><span>Vezes no dia</span><div class="dias">{#each [1, 2, 3, 4, 5, 6] as n (n)}<button type="button" aria-pressed={i.vezes_por_dia === n} onclick={() => (i.vezes_por_dia = n)}>{n}</button>{/each}</div></div>
              <div class="campo todo"><span>Ao marcar, perguntar</span><div class="linha quebra">{#each PERGUNTAS as [v, t] (t)}<button type="button" class="pilula" aria-pressed={i.pergunta === v} onclick={() => (i.pergunta = v)}>{t}</button>{/each}</div></div>
            </div>
          {/if}
        </li>
      {/each}
    </ol>
    {#if r.itens.length > 5}<p class="muito">São {r.itens.length}. Com mais de cinco, quase ninguém faz todos.</p>{/if}
    {#if modelos?.length && !r.itens.length}<div><h3>Modelos da clínica</h3><div class="linha quebra">{#each modelos as m (m.id)}<button type="button" class="pilula" onclick={() => comeca(undefined, m)}>{m.nome}</button>{/each}</div></div>{/if}
    {#if jeito.prontos.length}<div><h3>Para começar</h3><div class="prontos">{#each jeito.prontos.filter((t) => !r!.itens.some((i) => i.nome === leItem(t).nome)) as t (t)}<button type="button" class="pilula" onclick={() => poe(t)}>{leItem(t).nome}</button>{/each}</div></div>{/if}
    <label class="campo"><span>Recado para {quem}</span><textarea class="entrada" rows="2" maxlength="600" bind:value={r.recado} placeholder={jeito.exemplo.recado}></textarea></label>
    <div class="campo"><span>Até quando</span><div class="linha quebra">{#each PRAZOS as [t, n] (t)}{const d = $derived(n === null ? null : somaDias(r.de ?? sessao.hoje, n))}<button type="button" class="pilula" aria-pressed={r.ate === d} onclick={() => (r!.ate = d)}>{t}</button>{/each}{#if r.ate}<span class="apoio">{diaCheio(r.ate)}</span>{/if}</div></div>
    {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
    <div class="linha quebra"><button type="button" class="bt tinta" disabled={indo || !r.itens.length || r.nome.trim().length < 2} onclick={guarda}>{r.versao === null ? 'Passar para casa' : 'Guardar'}</button><button type="button" class="bt solto" disabled={!r.itens.length} onclick={viraModelo}>Guardar como modelo</button></div>
  </form>
{:else if p}
  <header class="linha larga quebra">
    <div><h2>{p.nome}</h2><p class="apoio">{p.resumo.ultimo_em ? `Marcou ${partes(p.resumo.ultimo_em, sessao.fuso).dia === sessao.hoje ? 'hoje' : diaCurto(partes(p.resumo.ultimo_em, sessao.fuso).dia)}, às ${horaDe(p.resumo.ultimo_em, sessao.fuso)}` : 'Ainda não marcou nada'}{p.ate ? `. Vai até ${diaCheio(p.ate)}` : ''}.</p></div>
    <div class="linha quebra">{#if pode}<button class="bt" onclick={() => comeca(p)}>Mudar</button>{/if}<button class="bt tinta" onclick={(e) => (pop = { de: origemDe(e) })}>No celular de {quem}</button></div>
  </header>
  <div class="numeros">
    <p>{#if p.resumo.esperados_7d}<b>{p.resumo.feitos_7d}</b> de {p.resumo.esperados_7d} em sete dias{:else}<b>{andamento(p, sessao.hoje)}</b>{/if}</p>
    {#if p.resumo.dor_media_7d !== null}<p><b>{escreve(p.resumo.dor_media_7d, 1)}</b> de dor, na média</p>{/if}
    {#if p.resumo.humor_media_7d !== null}<p><b>{escreve(p.resumo.humor_media_7d, 1)}</b> de humor, na média</p>{/if}
  </div>
  <div class="rola"><table>
    <thead><tr><th scope="col"><span class="so-leitor">Item</span></th>{#each DIAS as d (d)}<th scope="col" class={{ hoje: d === sessao.hoje }}>{D[new Date(`${d}T12:00:00Z`).getUTCDay()]}<small>{Number(d.slice(8))}</small></th>{/each}</tr></thead>
    <tbody>{#each grade as { i, casas }, k (i.id)}<tr>
      <th scope="row"><b>{i.nome}</b><span>{dizItem(i)}</span></th>
      {#each casas as c (c.dia)}<td>{#if c.cabem || c.feitas}<span class="casa" style:--n={Math.min(1, c.feitas / Math.max(1, c.cabem))} style:--k={k} title="{diaCurto(c.dia)}: {c.feitas} de {c.cabem}{c.nota !== null ? `, ${i.pergunta} ${c.nota}` : ''}"><i></i>{#if c.nota !== null}<b>{c.nota}</b>{/if}<span class="so-leitor">{c.feitas} de {c.cabem}{c.nota !== null ? `, ${i.pergunta} ${c.nota}` : ''}</span></span>{/if}</td>{/each}
    </tr>{/each}</tbody>
  </table></div>
  {#if grade.some((g) => g.casas.some((c) => c.nota !== null))}<p class="miudo">O número dentro da casa é a nota que {quem} deu naquele dia, de 0 a 10.</p>{/if}
  {#if escritos.length}<section class="disse"><h3>O que escreveu</h3>{#each escritos as x (x.id)}<div><p>{x.texto}</p><small>{x.item}, {x.dia === sessao.hoje ? 'hoje' : diaCurto(x.dia)}, {horaDe(x.quando, sessao.fuso)}{x.nota !== null ? `. Nota ${x.nota}` : ''}</small></div>{/each}</section>{/if}
  {#if p.recado}<p class="recado"><span>Seu recado</span>{p.recado}</p>{/if}
  {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
  {#if pode}<button class="bt solto fim" disabled={indo} onclick={() => faz(() => pede<Programa>('POST', `/para-casa/${p.id}/encerrar`, { versao: p.versao }), `${p.nome}: encerrado`)}>Encerrar este</button>{/if}
{:else}
  <div class="vazia"><h2>{jeito.nome}</h2><p class="apoio">{jeito.vazio}</p>{#if erro}<p class="erro" role="alert">{erro}</p>{/if}{#if pode}<button class="bt tinta" data-foco onclick={() => comeca()}>Montar</button>{/if}</div>
{/if}
{#if l && !r && foram.length}
  <button class="bt solto fim" aria-expanded={antigos} onclick={() => (antigos = !antigos)}>{antigos ? 'Fechar os de antes' : `Os de antes, ${foram.length}`}</button>
  {#if antigos}<ul class="antes surge">{#each foram as x (x.id)}<li><span class="cresce"><b>{x.nome}</b><small>{diaCurto(x.de)} a {x.encerrado_em ? diaCurto(partes(x.encerrado_em, sessao.fuso).dia) : x.ate ? diaCurto(x.ate) : 'hoje'}, {x.itens.length} itens</small></span>{#if pode && !p}<button class="bt" disabled={indo} onclick={() => faz(() => pede<Programa>('POST', `/para-casa/${x.id}/retomar`, { versao: x.versao, ate: somaDias(sessao.hoje, 28) }), `${x.nome}: retomado`)}>Retomar</button>{/if}</li>{/each}</ul>{/if}
{/if}
{#if pop && p}{const de = $derived(pop.de)}{#await import('../../pecas/PopLink.svelte') then { default: P }}<P assunto="para_casa" id={p.id} {nome} {de} onfecha={() => (pop = null)} />{/await}{/if}

<style>
  .titulo {
    flex: 1;
    min-width: 0;
    padding: 4px 0;
    border: 0;
    border-bottom: 1px solid var(--linha-forte);
    border-radius: 0;
    font-size: 17px;
    font-weight: 600;
  }
  .uma {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 5px 5px 5px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
  }
  .uma:focus-within {
    border-color: var(--cor);
    box-shadow: 0 0 0 3px var(--suave);
  }
  .uma input {
    flex: 1;
    min-width: 0;
    min-height: var(--alvo);
    border: 0;
    outline: 0;
    background: none;
    font-size: max(var(--campo), 15px);
  }
  .leu {
    margin-top: -6px;
    padding-left: 14px;
    color: var(--tinta-2);
  }
  .itens {
    display: grid;
  }
  .itens > li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 6px;
    border-bottom: 1px solid var(--linha);
  }
  .abre {
    display: grid;
    justify-items: start;
    padding: 9px 0;
    text-align: left;
  }
  .abre b,
  th b {
    font-weight: 600;
  }
  .abre span {
    color: var(--tinta-2);
    font-size: 13px;
  }
  .abre small {
    color: var(--tinta-3);
    font-size: 13px;
  }
  .ajusta {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(230px, 1fr));
    gap: 12px;
    padding: 4px 0 16px;
  }
  .ajusta .todo {
    grid-column: 1 / -1;
  }
  .dias {
    display: flex;
    gap: 4px;
  }
  .dias button {
    flex: 1;
    max-width: 44px;
    min-height: var(--alvo);
    text-align: center;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
  }
  .dias [aria-pressed='true'] {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
    font-weight: 600;
  }
  .prontos {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  h3 {
    margin-bottom: 7px;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 550;
  }
  .muito {
    color: var(--atencao);
    font-size: 13px;
  }
  .numeros {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 26px;
    margin: 14px 0 6px;
    color: var(--tinta-2);
  }
  .numeros b {
    margin-right: 3px;
    color: var(--tinta);
    font-size: 21px;
    font-weight: 600;
    letter-spacing: -0.02em;
  }
  .rola {
    overflow-x: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  thead th {
    padding: 4px 0 6px;
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 500;
    text-align: center;
  }
  thead small {
    display: block;
    font-size: 11px;
  }
  .hoje {
    color: var(--tinta);
    font-weight: 650;
  }
  tbody th {
    padding: 8px 14px 8px 0;
    text-align: left;
    font-weight: 400;
  }
  tbody th b,
  tbody th span {
    display: block;
  }
  tbody th span {
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  tbody tr {
    border-top: 1px solid var(--linha);
  }
  td {
    width: 40px;
    padding: 5px 2px;
  }
  /* A casa enche como um copo: metade das vezes, metade da cor. */
  .casa {
    position: relative;
    display: grid;
    place-items: center;
    height: 34px;
    overflow: hidden;
    border-radius: 7px;
    background: var(--bandeja);
    font-size: 13px;
  }
  .casa i {
    position: absolute;
    inset: 0;
    background: var(--cor);
    transform-origin: bottom;
    transform: scaleY(var(--n));
    animation: enche 620ms calc(var(--k) * 60ms) var(--curva) backwards;
  }
  .casa b {
    position: relative;
    color: var(--sobre-cor);
  }
  @keyframes enche {
    from {
      transform: scaleY(0);
    }
  }
  .disse {
    margin-top: 18px;
  }
  .disse > div {
    padding: 8px 0;
    border-top: 1px solid var(--linha);
  }
  .disse p {
    white-space: pre-line;
  }
  small {
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .recado {
    margin-top: 14px;
    white-space: pre-line;
  }
  .recado span {
    display: block;
    color: var(--tinta-3);
    font-size: 12.5px;
  }
  .fim {
    margin: 12px 0 0 -10px;
  }
  .antes li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 0;
    border-top: 1px solid var(--linha);
  }
  .antes b,
  .antes small {
    display: block;
  }
  .vazia {
    display: grid;
    justify-items: start;
    gap: 8px;
  }
  @media (max-width: 760px) {
    td {
      width: 30px;
    }
    .casa {
      height: 40px;
    }
    tbody th {
      padding-right: 8px;
    }
  }
  /* No bolso o nome fica em cima e os sete dias usam a largura toda. */
  @media (max-width: 480px) {
    table,
    thead,
    tbody {
      display: block;
    }
    tr {
      display: grid;
      grid-template-columns: repeat(7, minmax(0, 1fr));
    }
    thead th:first-child {
      display: none;
    }
    tbody tr {
      padding-bottom: 6px;
    }
    tbody th {
      grid-column: 1 / -1;
      padding: 8px 0 2px;
    }
    td {
      width: auto;
    }
  }
</style>
