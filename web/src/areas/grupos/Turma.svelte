<script lang="ts">
  import { onMount } from 'svelte';
  import { le, pede, recado } from '../../nucleo/api';
  import { festa } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { partes } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import Icone from '../../pecas/Icone.svelte';
  import Caixinha from '../../pecas/novas/Caixinha.svelte';
  import Faixa from '../../pecas/novas/Faixa.svelte';
  import Osso from '../../pecas/novas/Osso.svelte';
  import { diferenca, escreve } from '../numero';
  import type { PlanoCurto } from '../nutricao/tipos';
  import { faltaOuFaz } from '../tempo';
  import { ultimos } from './feitos';
  import { avisadosAntes, cabe, daRegua, dizAvisos, eixo, emPartes, leKcal, linhas, MAIOR, MENOR, naRegua, PASSO, type Linha } from './regra';
  import type { Feito, GrupoAberto, Metas } from './tipos';

  /**
   * A turma inteira numa régua só: o risco é o que a conta sugere, a bola é o que a pessoa decide, e o modelo passa por
   * todos. Dá para ver quem foge do grupo antes de criar qualquer plano.
   */
  const { g, so, onfim, onfez, onmede }: { g: GrupoAberto; so: Id[] | null; onfim: () => void; onfez: () => void; onmede: (l: Id[]) => void } = $props();
  let modelos = $state.raw<PlanoCurto[] | null>(null);
  let metas = $state.raw<Metas | null>(null);
  let l = $state<Linha[]>([]);
  let modelo = $state<Id | null>(null);
  let e = $state.raw(eixo([]));
  let erro = $state('');
  let indo = $state(false);
  let puxa = $state<Id | null>(null);
  // svelte-ignore state_referenced_locally
  const antes = ultimos.grupo === g.id ? ultimos : null;
  let feitos = $state.raw<Feito[]>(antes?.feitos ?? []);
  /** O que já foi para o servidor não vai outra vez, mesmo que a segunda parte da turma falhe. */
  let pediu = $state.raw<Record<Id, number | null>>(antes?.pediu ?? {});
  async function busca(): Promise<void> {
    erro = '';
    try {
      const [a, b] = await Promise.all([le<{ itens: PlanoCurto[] }>('/modelos-alimentares'), le<Metas>(`/grupos/${g.id}/metas-sugeridas`)]);
      modelos = a.itens;
      metas = b;
      modelo ??= a.itens.length === 1 ? a.itens[0]!.id : null;
      l = linhas(g.pessoas, b.itens, so, uuid7);
      e = eixo([...l.map((x) => x.kcal), ...a.itens.map((m) => m.kcal)]);
    } catch (x) {
      erro = recado(x);
    }
  }
  onMount(() => void (antes || busca()));
  const m = $derived(modelos?.find((x) => x.id === modelo) ?? null);
  /** Modelo sem energia somada não tem de onde tirar proporção: todos saem iguais a ele. */
  const mexe = $derived(!m || m.kcal !== null);
  const vao = $derived(l.filter((x) => x.dentro));
  const semConta = $derived(vao.filter((x) => x.kcal === null).length);
  const fora = $derived(l.filter((x) => !x.dentro && x.sugerida === null && !x.nota));
  const mexidas = $derived(vao.some((x) => x.kcal !== x.sugerida));
  function poe(x: Linha, n: number | null): void {
    x.kcal = n === null ? null : cabe(Math.round(n));
    if (x.kcal !== null && (x.kcal < e.de || x.kcal > e.ate)) e = eixo([...l.map((y) => y.kcal), m?.kcal ?? null]);
  }
  function puxou(x: Linha, ev: PointerEvent): void {
    const r = (ev.currentTarget as HTMLElement).closest('.trilho')!.getBoundingClientRect();
    x.kcal = daRegua(e, (ev.clientX - r.x) / r.width);
  }
  function tecla(x: Linha, ev: KeyboardEvent): void {
    const d = { ArrowLeft: -PASSO, ArrowDown: -PASSO, ArrowRight: PASSO, ArrowUp: PASSO, PageDown: -PASSO * 4, PageUp: PASSO * 4 }[ev.key];
    if (d) poe(x, (x.kcal ?? m?.kcal ?? 2000) + d);
    else if (ev.key === 'Delete' || ev.key === 'Backspace') x.kcal = null;
    else return;
    ev.preventDefault();
  }
  const todos = (d: number | null): void => { for (const x of vao) if (d === null) x.kcal = x.sugerida === null ? null : cabe(x.sugerida); else if (x.kcal !== null) poe(x, x.kcal + d); };
  async function cria(): Promise<void> {
    if (!m || indo) return;
    indo = true;
    erro = '';
    try {
      for (const parte of emPartes(vao)) {
        const r = await pede<{ pessoas: Feito[] }>('POST', `/grupos/${g.id}/planos`, { modelo_id: m.id, pessoas: parte.map((x) => ({ paciente_id: x.paciente.id, plano_id: x.plano_id, kcal: mexe ? x.kcal : null })) }, { repete: true });
        pediu = { ...pediu, ...Object.fromEntries(parte.map((x) => [x.paciente.id, mexe ? x.kcal : null])) };
        feitos = [...feitos, ...r.pessoas];
        Object.assign(ultimos, { grupo: g.id, feitos, pediu });
        const foi = new Set(parte.map((x) => x.paciente.id));
        l = l.filter((x) => !foi.has(x.paciente.id));
      }
      onfez();
      festa.mostra(feitos.length === 1 ? 'Rascunho criado' : `${feitos.length} rascunhos criados`, 'Nenhum está valendo. Abra, confira e ponha para valer.');
      scrollTo({ top: 0 });
    } catch (x) {
      erro = recado(x);
    }
    indo = false;
  }
  const pronto = $derived(feitos.length > 0 && !vao.length);
  /** Desfez, ou apagou o rascunho em outra tela: sai daqui também. Só depois de o grupo chegar com eles, para a lista não piscar vazia. */
  const noGrupo = $derived(new Set(g.pessoas.flatMap((p) => [p.plano?.id, p.rascunho?.id])));
  let chegou = $state(false);
  $effect(() => {
    if (feitos.some((x) => noGrupo.has(x.plano_id))) chegou = true;
    else if (chegou && feitos.length) {
      ultimos.grupo = '';
      onfim();
    }
  });
  const vistos = $derived(avisadosAntes(chegou ? feitos.filter((x) => noGrupo.has(x.plano_id)) : feitos));
  const comAviso = $derived(vistos.filter((x) => x.avisos.length).length);
</script>

<Faixa>
  <button class="bt solto volta" onclick={onfim}><Icone nome="esq" />{g.nome}</button>
  <span class="cresce"></span>
  {#if !pronto && l.length && modelos?.length}<button class="bt tinta" disabled={!m || !vao.length || indo} onclick={cria}>{indo ? 'Criando' : `Criar ${!vao.length ? 'rascunhos' : vao.length === 1 ? '1 rascunho' : `${vao.length} rascunhos`}`}</button>{:else if pronto}<button class="bt" onclick={onfim}>Voltar ao grupo</button>{/if}
</Faixa>
<div class="pagina pilha">
  <div><h1>{pronto ? 'Rascunhos da turma' : 'Plano para a turma'}</h1><p class="apoio">{pronto ? 'Nenhum está valendo. Quem põe para valer é você, um por um, depois de conferir.' : 'Cada pessoa ganha um rascunho a partir do mesmo modelo. Nada passa a valer sozinho.'}</p></div>
  {#if erro}<p class="erro" role="alert">{erro} {#if !metas}<button class="bt link" onclick={busca}>Tentar de novo</button>{/if}</p>{/if}

  {#if feitos.length}
    {#if comAviso}<p class="aviso sobe"><Icone nome="alerta" /><span>{comAviso === 1 ? 'Um rascunho leva' : `${comAviso} rascunhos levam`} comida que bate com alergia da ficha. {comAviso === 1 ? 'Ele vem' : 'Eles vêm'} primeiro.</span></p>{/if}
    <ul class="feitos">
      {#each vistos as x, i (x.plano_id)}
        <li class="sobe" style:--i={i}>
          <div class="cresce"><b>{x.paciente.nome}</b>{#if x.avisos.length}<p class="alergia"><Icone nome="alerta" />{dizAvisos(x.avisos)}</p>{/if}</div>
          <span class="ficou">{x.kcal === null ? 'igual ao modelo' : `${escreve(x.kcal, 0)} kcal`}{#if x.kcal !== null && pediu[x.paciente.id] != null && Math.round(x.kcal) !== pediu[x.paciente.id]}<small>você pediu {escreve(pediu[x.paciente.id], 0)}</small>{/if}</span>
          <button class="bt" onclick={() => rota.vai(`/plano/${x.plano_id}`)} aria-label="Abrir o rascunho de {x.paciente.nome}">Abrir</button>
        </li>
      {/each}
    </ul>
    {#if vistos.some((x) => x.kcal !== null && pediu[x.paciente.id] != null && Math.round(x.kcal) !== pediu[x.paciente.id])}<p class="miudo">A comida anda de 5 em 5 gramas, por isso o total fica perto do pedido, e não igual.</p>{/if}
  {/if}

  {#if !pronto}
    {#if !metas || !modelos}{#if !erro}<Osso n={7} alto={48} />{/if}
    {:else if !modelos.length}
      <div class="vazia"><h2>Falta um modelo para copiar</h2><p class="apoio">Monte um plano uma vez, abra Mais e guarde como modelo. Ele aparece aqui, sem o nome de ninguém, e serve para todas as turmas.</p><button class="bt tinta" onclick={() => rota.vai('/plano')}>Ir para os planos</button></div>
    {:else}
      <section class="modelos" aria-label="Modelo">
        <h2>De qual modelo</h2>
        <div role="radiogroup" aria-label="De qual modelo">{#each modelos as x, i (x.id)}<button role="radio" aria-checked={x.id === modelo} class="carta sobe" style:--i={i} onclick={() => (modelo = x.id)}><b>{x.nome}</b><small>{x.kcal === null ? 'sem energia somada' : `${escreve(x.kcal, 0)} kcal`}</small></button>{/each}</div>
      </section>
      {#if !mexe}<p class="aviso">Este modelo não tem energia somada. Os rascunhos saem iguais a ele, sem ajuste por pessoa.</p>{/if}
      <section class={{ parada: !mexe }}>
        <header class="linha larga quebra"><h2>Energia de cada um</h2>
          {#if mexe && vao.length}<div class="linha quebra"><button class="bt" onclick={() => todos(-100)}>Menos 100 em todos</button><button class="bt" onclick={() => todos(100)}>Mais 100 em todos</button>{#if mexidas}<button class="bt solto" onclick={() => todos(null)}>Voltar ao sugerido</button>{/if}</div>{/if}
        </header>
        <p class="conta">O risco é o sugerido: {metas.formula.toLowerCase()}. Fonte: {metas.fonte}. É conta publicada sobre a última medida, não conselho. A bola é o que você decide.</p>
        {#if fora.length && !so}<div class="sem"><p class="cresce">{fora.length === 1 ? 'Uma pessoa ficou de fora porque está' : `${fora.length} pessoas ficaram de fora porque estão`} sem medida para a conta.</p><button class="bt" onclick={() => onmede(fora.map((x) => x.paciente.id))}>Medir antes</button><button class="bt" onclick={() => { for (const x of fora) x.dentro = true; }}>Pôr com a energia do modelo</button></div>{/if}
        <div class="mesa">
          <div class="regua" aria-hidden="true"><div class="trilho">{#each e.marcas as n (n)}<span style:left="{naRegua(e, n)}%">{escreve(n, 0)}</span>{/each}{#if m?.kcal}<b style:left="{naRegua(e, m.kcal)}%">modelo</b>{/if}</div></div>
          <ul>
            {#each l as x (x.paciente.id)}
              {const lugar = $derived(x.kcal ?? m?.kcal ?? null)}
              {const meta = $derived(metas.itens.find((y) => y.paciente.id === x.paciente.id))}
              <li class={{ fora: !x.dentro, leva: puxa === x.paciente.id }}>
                <Caixinha nome="{x.paciente.nome} entra" sim={x.dentro} onmuda={() => (x.dentro = !x.dentro)} />
                <div class="nome"><b>{x.paciente.nome}</b><small>{[x.nota, x.sugerida === null ? (x.falta ?? 'sem conta') : meta?.quando ? `conta de ${faltaOuFaz(partes(meta.quando, sessao.fuso).dia, sessao.hoje)}` : ''].filter(Boolean).join('. ')}</small></div>
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div class="trilho" onpointerdown={(ev) => { if (!x.dentro || !mexe || ev.pointerType !== 'mouse') return; puxa = x.paciente.id; puxou(x, ev); (ev.currentTarget.querySelector('.bola') as HTMLElement).focus({ preventScroll: true }); ev.currentTarget.setPointerCapture(ev.pointerId); }} onpointermove={(ev) => puxa === x.paciente.id && puxou(x, ev)} onpointerup={() => (puxa = null)} onpointercancel={() => (puxa = null)}>
                  {#if m?.kcal}<i class="mod" style:left="{naRegua(e, m.kcal)}%"></i>{/if}
                  {#if x.sugerida !== null}
                    {#if x.kcal !== null}<i class="vao" style:left="{naRegua(e, Math.min(x.kcal, x.sugerida))}%" style:width="{Math.abs(naRegua(e, x.kcal) - naRegua(e, x.sugerida))}%"></i>{/if}
                    <i class="sug" style:left="{naRegua(e, x.sugerida)}%"></i>
                  {/if}
                  {#if lugar !== null && mexe}<span class={['bola', { solta: x.kcal === null }]} style:left="{naRegua(e, lugar)}%" role="slider" tabindex={x.dentro ? 0 : -1} aria-label="Energia de {x.paciente.nome}" aria-valuemin={MENOR} aria-valuemax={MAIOR} aria-valuenow={lugar} aria-valuetext={x.kcal === null ? 'igual ao modelo' : `${escreve(x.kcal, 0)} kcal`} aria-disabled={!x.dentro} onkeydown={(ev) => tecla(x, ev)}
                    onpointerdown={(ev) => { if (!x.dentro || ev.pointerType === 'mouse') return; puxa = x.paciente.id; ev.currentTarget.setPointerCapture(ev.pointerId); }}></span>{/if}
                </div>
                <label class="num"><span class="so-leitor">Energia de {x.paciente.nome}, em kcal</span><input inputmode="numeric" autocomplete="off" disabled={!x.dentro || !mexe} placeholder="modelo" value={x.kcal === null ? '' : escreve(x.kcal, 0)} onfocus={(ev) => ev.currentTarget.select()} onkeydown={(ev) => { if (ev.key === 'Enter') { const v = [...document.querySelectorAll<HTMLInputElement>('.mesa .num input:not(:disabled)')]; v[v.indexOf(ev.currentTarget) + 1]?.focus(); } }} onchange={(ev) => { poe(x, leKcal(ev.currentTarget.value)); ev.currentTarget.value = x.kcal === null ? '' : escreve(x.kcal, 0); }} /><i>kcal</i></label>
                <span class="dif">{!x.dentro ? 'fica de fora' : x.kcal === null ? 'igual ao modelo' : x.sugerida !== null && x.kcal !== cabe(x.sugerida) ? `${diferenca(x.kcal, x.sugerida, 0)} do sugerido` : x.sugerida !== null ? 'o sugerido' : ''}</span>
              </li>
            {/each}
          </ul>
        </div>
        {#if semConta && mexe}<p class="miudo">{semConta === 1 ? 'Uma pessoa está' : `${semConta} pessoas estão`} sem conta: o rascunho sai igual ao modelo, a não ser que você escreva a energia.</p>{/if}
      </section>
    {/if}
  {/if}
</div>

<style>
  .volta {
    justify-content: flex-start;
    margin-left: -12px;
    padding-left: 6px;
  }
  .pilha {
    gap: 20px;
  }
  h2 {
    margin-bottom: 8px;
  }
  .modelos [role='radiogroup'] {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .carta {
    min-width: 168px;
    min-height: 52px;
    padding: 9px 14px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
  }
  .carta[aria-checked='true'] {
    border-color: var(--cor);
    background: var(--suave);
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .conta {
    max-width: 860px;
    margin: 6px 0 14px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .regua,
  li {
    display: grid;
    grid-template-columns: var(--alvo) 210px minmax(0, 1fr) 112px 128px;
    gap: 0 14px;
    align-items: center;
  }
  .regua {
    height: 34px;
    border-bottom: 1px solid var(--linha-forte);
  }
  .regua .trilho {
    grid-column: 3;
    height: 100%;
  }
  .regua span,
  .regua b {
    position: absolute;
    bottom: 5px;
    translate: -50% 0;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .regua b {
    bottom: 19px;
    color: var(--tinta);
    transition: left 420ms var(--curva);
  }
  li {
    min-height: 52px;
    border-bottom: 1px solid var(--linha);
    transition: opacity 200ms, background-color 160ms;
  }
  li.leva,
  li:focus-within {
    background: linear-gradient(90deg, transparent, var(--nevoa) 12%, var(--nevoa) 88%, transparent);
  }
  .nome {
    min-width: 0;
  }
  .nome b {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nome small {
    font-size: 12.5px;
    line-height: 1.3;
  }
  .trilho {
    position: relative;
    height: 44px;
  }
  li .trilho::before {
    content: '';
    position: absolute;
    inset: calc(50% - 1px) 0 auto;
    height: 2px;
    border-radius: 2px;
    background: var(--linha);
  }
  li .trilho > * {
    position: absolute;
    top: 50%;
  }
  .mod {
    top: 0 !important;
    width: 0;
    height: 100%;
    border-left: 1.5px dashed var(--linha-forte);
    transition: left 420ms var(--curva);
  }
  .sug {
    width: 2px;
    height: 18px;
    border-radius: 2px;
    background: var(--tinta-2);
    translate: -50% -50%;
  }
  .vao {
    height: 4px;
    border-radius: 2px;
    background: var(--cor);
    translate: 0 -50%;
  }
  .bola {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    translate: -50% -50%;
    cursor: grab;
    touch-action: none;
  }
  .bola::before {
    content: '';
    width: 18px;
    height: 18px;
    border: 2px solid var(--sobre-cor);
    border-radius: 50%;
    background: var(--cor);
    transition: transform 200ms var(--curva);
  }
  .bola:hover::before,
  .leva .bola::before {
    transform: scale(1.2);
  }
  .solta::before {
    border-style: dashed;
    background: var(--papel);
  }
  .bola:focus-visible {
    outline: none;
  }
  .bola:focus-visible::before {
    outline: 2px solid var(--tinta);
    outline-offset: 3px;
  }
  .leva .bola {
    cursor: grabbing;
  }
  .num {
    position: relative;
  }
  .num input {
    width: 100%;
    height: var(--alvo);
    padding: 0 40px 0 8px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-p);
    background: var(--papel);
    font-weight: 600;
    text-align: right;
  }
  .num input::placeholder {
    font-weight: 400;
  }
  .num input:focus {
    outline: none;
    border-color: var(--tinta);
    box-shadow: 0 0 0 3px rgb(249 181 43 / 0.35);
  }
  .num i {
    position: absolute;
    right: 9px;
    top: 50%;
    translate: 0 -50%;
    color: var(--tinta-3);
    font-size: 12px;
    font-style: normal;
    pointer-events: none;
  }
  .dif {
    color: var(--tinta-2);
    font-size: 13px;
    white-space: nowrap;
  }
  .fora .nome,
  .fora .trilho,
  .fora .num {
    opacity: 0.4;
  }
  .parada .trilho {
    opacity: 0.35;
  }
  .aviso {
    display: flex;
    gap: 10px;
    padding: 11px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .sem {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 14px;
    padding: 10px 10px 10px 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .sem p {
    min-width: 240px;
  }
  .feitos {
    border: 1px solid var(--linha);
    border-radius: var(--r-g);
  }
  .feitos li {
    display: flex;
    gap: 14px;
    min-height: 56px;
    padding: 8px 10px 8px 16px;
  }
  .feitos li:last-child {
    border: 0;
  }
  .alergia {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    margin-top: 2px;
    color: var(--critico);
    font-size: 13px;
  }
  .ficou {
    text-align: right;
  }
  .ficou small {
    font-size: 12.5px;
  }
  .vazia {
    display: grid;
    justify-items: start;
    gap: 6px;
    max-width: 640px;
    padding: 34px 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  .vazia h2 {
    margin: 0;
  }
  .vazia .bt {
    margin-top: 8px;
  }
  @media (pointer: coarse) {
    .num input {
      font-size: 16px;
    }
  }
  @media (max-width: 1100px) {
    .regua,
    .mesa li {
      grid-template-columns: var(--alvo) 170px minmax(0, 1fr) 104px;
    }
    .dif {
      display: none;
    }
  }
  /* No celular a régua desce para a linha dela e ganha a largura toda do dedo. */
  @media (max-width: 760px) {
    .regua {
      position: sticky;
      top: 54px;
      z-index: 2;
      display: block;
      padding: 0 22px;
      background: var(--papel);
    }
    .mesa li {
      grid-template-columns: var(--alvo) minmax(0, 1fr) 108px;
      gap: 0 8px;
      padding: 8px 0 2px;
    }
    .mesa .nome b {
      white-space: normal;
    }
    li .trilho {
      grid-column: 1 / -1;
      grid-row: 2;
      margin: 0 22px;
    }
    .carta {
      flex: 1 1 140px;
      min-width: 0;
    }
    .regua span:nth-child(even) {
      display: none;
    }
  }
</style>
