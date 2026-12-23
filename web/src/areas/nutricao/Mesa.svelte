<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { desfazVez } from './volta';
  import { aprende, despensa, medidas, Mesa } from './mesa.svelte';
  import Refeicao from './Refeicao.svelte';
  import Regua from './Regua.svelte';
  import { COMUNS, comQuanto } from './regra';
  import type { Alimento, Item, Plano, PlanoCurto, Refeicao as R } from './tipos';
  import { escreve } from '../numero';
  import { le, pede, recado } from '../../nucleo/api';
  import { avisos, festa } from '../../nucleo/avisos.svelte';
  import { uuid7 } from '../../nucleo/id';
  import { pedidos } from '../../nucleo/pedidos.svelte';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { anos, diaCheio, idade } from '../../nucleo/tempo';
  import type { Paciente } from '../../nucleo/tipos';
  import { primeiro } from '../../nucleo/texto';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Pessoa from '../../pecas/Pessoa.svelte';
  import Pop from '../../pecas/Pop.svelte';

  /** O dia inteiro como uma mesa posta: refeições em ordem, cada comida com a sua medida, e a soma andando em cima. */
  const { id }: { id: string } = $props();
  // svelte-ignore state_referenced_locally
  const m = new Mesa(id);
  let dono = $state.raw<Paciente | null>(null);
  let vez = $state('');
  /** No celular a régua rola embora, e sobra dela um fio com o total. */
  let longe = $state(false);
  type Q = { q: 'compras' | 'papel' | 'celular' | 'valer' | 'mais' | 'modelo' | 'meta'; de: Origem } | { q: 'trocas' | 'medida'; r: R; i: Item; de: Origem } | { q: 'receita'; id: string | null; nome: string; r: string; de: Origem } | { q: 'alimento'; nome: string; r: string; de: Origem };
  let pop = $state.raw<Q | null>(null);
  const fecha = (): void => void (pop = null);
  const pode = sessao.pode('EditarProntuario');
  onMount(() => {
    void m.busca().then(() => {
      if (m.p?.paciente_id) le<Paciente>(`/pacientes/${m.p.paciente_id}`).then((x) => (dono = x), () => {});
    });
    return () => void m.guarda();
  });
  // Voltar um passo pelo Desfazer muda o plano no servidor: lê de novo.
  $effect(() => {
    if (desfazVez()) untrack(() => void m.busca());
  });
  const nome = $derived(dono ? (dono.nome_social ?? dono.nome) : '');
  const SIT = { rascunho: 'Rascunho', valendo: 'Valendo', encerrado: 'Encerrado', modelo: 'Modelo da clínica' } as const;
  const datas = $derived(m.p?.de ? `desde ${diaCheio(m.p.de)}${m.p.ate ? ` até ${diaCheio(m.p.ate)}` : ''}` : '');
  const salvo = $derived({ salvo: 'Salvo', esperando: 'Salvando', salvando: 'Salvando', sem_conexao: 'Sem conexão. O que você mudou está nesta tela', recusado: m.recusa, conflito: 'O plano mudou em outro lugar' }[m.estado]);
  const usadas = $derived(new Set(m.refeicoes.map((r) => r.nome.toLowerCase())));
  const avisosDaFicha = $derived([...new Map((m.p?.avisos ?? []).map((a) => [`${a.alimento}/${a.alergia}`, a])).values()]);
  const dentro = $derived(m.refeicoes.some((r) => r.itens.length));
  function foca(r: string | undefined): void {
    setTimeout(() => document.querySelector<HTMLElement>(`[data-acha="${r}"]`)?.focus(), 60);
  }
  function entra(r: string, a: Alimento | null): void {
    if (!a) return;
    const i = m.poe(r, a);
    setTimeout(() => { const x = document.querySelector<HTMLInputElement>(`[data-q="${i.id}"]`); x?.focus(); x?.select(); }, 180);
  }
  let indo = $state(false);
  let erro = $state('');
  async function faz(f: () => Promise<void>): Promise<void> {
    indo = true;
    erro = '';
    try {
      await f();
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  const copia = (): Promise<void> =>
    faz(async () => {
      const p = await pede<Plano>('POST', `/planos-alimentares/${id}/copiar`, { id: uuid7() }, { repete: true });
      avisos.mostra('Cópia em rascunho. A que vale continua valendo');
      rota.vai(`/plano/${p.id}`);
    });
  let nomeModelo = $state('');
</script>

<svelte:window onpagehide={() => void m.guarda()} onbeforeunload={(e) => { if (m.pendente && m.edita) e.preventDefault(); }} />

<div class="pagina">
  {#if m.erro}<p class="erro" role="alert">{m.erro} <button class="bt link" onclick={() => m.busca()}>Tentar de novo</button></p>
  {:else if !m.p}<Osso n={8} alto={44} />
  {:else}
    <header class="linha larga quebra">
      <div class="cresce">
        {#if m.edita}<h1><span class="so-leitor">Plano alimentar</span><input aria-label="Nome do plano" value={m.nome} maxlength="120" oninput={(e) => { const v = e.currentTarget.value; m.mexe(() => (m.nome = v)); }} /></h1>{:else}<h1>{m.nome}</h1>{/if}
        <p class="sub">{#if dono}<b><Pessoa id={dono.id} {nome} /></b>{idade(dono.nascimento, sessao.hoje) === null ? '' : ` ${anos(idade(dono.nascimento, sessao.hoje))}`}{'. '}{/if}{SIT[m.p.situacao]}{datas ? ` ${datas}` : ''}{m.p.por && !m.edita ? `, por ${m.p.por}` : ''}{#if m.edita}.<span class={['salvo', m.estado]} role="status">{salvo}{#if m.estado === 'conflito'}<button class="bt link" onclick={() => m.busca()}>Ver o que está salvo</button>{/if}</span>{/if}</p>
      </div>
      <div class="linha quebra acoes">
        {#if pedidos.consulta && pedidos.consulta.paciente === m.p.paciente_id}<button class="bt solto" onclick={() => rota.vai(`/atendimento/${pedidos.consulta!.id}`)}>Voltar à consulta</button>{/if}
        <button class="bt" onclick={(e) => (pop = { q: 'compras', de: origemDe(e) })}>Compras</button>
        <button class="bt" onclick={async (e) => { const de = origemDe(e); await m.guarda(); pop = { q: 'papel', de }; }}>Papel</button>
        {#if m.p.situacao === 'valendo'}<button class="bt" onclick={(e) => (pop = { q: 'celular', de: origemDe(e) })}>No celular</button>{/if}
        {#if pode}<button class="bt" onclick={(e) => (pop = { q: 'mais', de: origemDe(e) })}>Mais</button>{/if}
        {#if pode && m.p.situacao === 'rascunho'}<button class="bt tinta" disabled={!dentro} onclick={(e) => { erro = ''; pop = { q: 'valer', de: origemDe(e) }; }}>Passar a valer</button>{:else if pode && (m.p.situacao === 'valendo' || m.p.situacao === 'encerrado')}<button class="bt tinta" disabled={indo} onclick={copia}>Mudar numa cópia</button>{/if}
      </div>
    </header>
    {#if erro && pop?.q !== 'valer'}<p class="erro" role="alert">{erro}</p>{/if}

    <div class="preso" {@attach (el) => { const o = new IntersectionObserver(([x]) => (longe = !x!.isIntersecting), { rootMargin: '-60px 0px 0px' }); o.observe(el); return () => o.disconnect(); }}><Regua {m} {vez} onvez={(x) => (vez = x)} onmeta={(de) => (pop = { q: 'meta', de })} /></div>
    {#if longe}{const k = $derived(Math.round(m.dia.v['kcal'] ?? 0))}<p class="tira" aria-hidden="true"><b>{escreve(k, 0)}</b> {m.meta?.kcal ? `de ${escreve(m.meta.kcal, 0)} kcal` : 'kcal'}<i style:width="{m.meta?.kcal ? Math.min(100, (k / m.meta.kcal) * 100) : 0}%"></i></p>{/if}

    {#if m.refeicoes.length}
      <table>
        <caption class="so-leitor">Refeições do dia</caption>
        <colgroup><col /><col class="cq" /><col class="cg" /><col class="cn" /><col class="cn" /><col class="cn" /><col class="cn" /><col class="ca" /></colgroup>
        <thead><tr><th scope="col">Comida</th><th scope="col">Quanto</th><th scope="col" class="num">Peso</th><th scope="col" class="num">kcal</th><th scope="col" class="num">Prot.</th><th scope="col" class="num">Carb.</th><th scope="col" class="num">Gord.</th><th><span class="so-leitor">Ações</span></th></tr></thead>
        {#each m.refeicoes as r (r.id)}<Refeicao {m} {r} {vez} onvez={(x) => (vez = x)} ontrocas={(q, i, de) => (pop = { q: 'trocas', r: q, i, de })} onmedida={(q, i, de) => (pop = { q: 'medida', r: q, i, de })} onreceita={(x, n, q, de) => (pop = { q: 'receita', id: x, nome: n, r: q, de })} onalimento={(n, q, de) => (pop = { q: 'alimento', nome: n, r: q, de })} />{/each}
      </table>
    {:else}
      <div class="vazia"><h2>A mesa está vazia</h2><p class="apoio">Ponha as refeições do dia, depois digite três letras do alimento. A soma aparece em cima.</p>{#if m.edita}<button class="bt tinta" onclick={() => foca(m.novaRefeicao(COMUNS)[0]?.id)}>Pôr as seis refeições</button>{/if}</div>
    {/if}
    {#if m.edita}
      <div class="linha quebra por" role="group" aria-label="Pôr refeição"><span class="apoio">Pôr</span>{#each COMUNS.filter(([n]) => !usadas.has(n.toLowerCase())) as x (x[0])}<button class="pilula" onclick={() => foca(m.novaRefeicao([x])[0]?.id)}>{x[0]}</button>{/each}<button class="pilula" onclick={() => foca(m.novaRefeicao([['Refeição', null]])[0]?.id)}>Outra</button>
        <span class="miudo teclas"><kbd>Enter</kbd> vai da comida para o quanto e volta. <kbd>Alt</kbd> <kbd>↑</kbd> muda de lugar.</span></div>
      <label class="campo"><span>Orientações</span><textarea class="entrada" rows="4" maxlength="8000" value={m.orientacoes} oninput={(e) => { const v = e.currentTarget.value; m.mexe(() => (m.orientacoes = v)); }} placeholder="Água, horário, o que evitar. Vai no papel e no celular."></textarea></label>
    {:else if m.orientacoes}<section class="ori"><h2>Orientações</h2><p>{m.orientacoes}</p></section>{/if}
  {/if}
</div>

{#if pop && m.p}
  {const de = $derived(pop.de)}
  {#if pop.q === 'trocas'}{const x = $derived(pop)}{#await import('./PopTrocas.svelte') then { default: P }}<P {m} r={x.r} i={x.i} {de} onfecha={fecha} />{/await}
  {:else if pop.q === 'medida'}{const x = $derived(pop)}{#await import('./PopMedida.svelte') then { default: P }}<P alimento={x.i.nome} tem={medidas(x.i)} {de} onfecha={fecha} onpronto={(y, n) => { aprende(x.i.alimento_id, y); m.mudaItem(x.r.id, x.i.id, (z) => comQuanto({ ...z, medida: y.nome }, despensa.get(z.alimento_id), n)); }} />{/await}
  {:else if pop.q === 'receita'}{const x = $derived(pop)}{#await import('./PopReceita.svelte') then { default: P }}<P id={x.id} nome={x.nome} {de} onfecha={fecha} onpronto={(a) => (x.id ? void 0 : entra(x.r, a))} />{/await}
  {:else if pop.q === 'alimento'}{const x = $derived(pop)}{#await import('./PopAlimento.svelte') then { default: P }}<P nome={x.nome} {de} onfecha={fecha} onpronto={(a) => entra(x.r, a)} />{/await}
  {:else if pop.q === 'meta'}{#await import('./PopMeta.svelte') then { default: P }}<P {m} paciente={m.p.paciente_id} {de} onfecha={fecha} />{/await}
  {:else if pop.q === 'compras'}{#await m.guarda().then(() => import('./PopCompras.svelte')) then { default: P }}<P {id} nome={m.nome} {de} onfecha={fecha} />{/await}
  {:else if pop.q === 'papel'}{#await import('../../papel/VerPapel.svelte') then { default: P }}<P titulo={m.nome} sub={nome} folhas={[{ nome: 'Plano', caminho: `/planos-alimentares/${id}/papel` }]} {de} onfecha={fecha} />{/await}
  {:else if pop.q === 'celular'}{#await import('../../pecas/PopLink.svelte') then { default: P }}<P assunto="plano_alimentar" {id} {nome} {de} onfecha={fecha} />{/await}
  {:else if pop.q === 'mais'}
    <Pop titulo="Mais ações" limpo {de} largura={270} onfecha={fecha}>{#snippet children(f)}<div class="itens">
      <button data-foco onclick={() => { f(); void copia(); }}>Fazer uma cópia</button>
      {#if m.p!.situacao !== 'modelo'}<button onclick={() => { nomeModelo = m.nome; pop = { q: 'modelo', de }; }}>Guardar como modelo</button>{/if}
      {#if m.p!.situacao === 'valendo'}<button onclick={() => { f(); void faz(async () => { await m.faz('encerrar'); avisos.mostra('Plano encerrado'); }); }}>Encerrar o plano</button>{/if}
    </div>{/snippet}</Pop>
  {:else if pop.q === 'modelo'}
    <Pop titulo="Guardar como modelo" sub="Vai a comida e as orientações. O nome de quem é não vai." {de} largura={380} onfecha={fecha}>{#snippet children(f)}<form class="pilha" onsubmit={(e) => { e.preventDefault(); void faz(async () => { await m.guarda(); await pede<PlanoCurto>('POST', `/planos-alimentares/${id}/modelo`, { nome: nomeModelo.trim() || m.nome }); avisos.mostra('Guardado para os próximos planos'); f(); }); }}><label class="campo"><span>Nome do modelo</span><input class="entrada" data-foco bind:value={nomeModelo} maxlength="120" /></label>{#if erro}<p class="erro">{erro}</p>{/if}<button class="bt tinta todo" disabled={indo}>Guardar</button></form>{/snippet}</Pop>
  {:else if pop.q === 'valer'}
    <Pop titulo="Passar a valer" sub="O texto fica travado. O plano de antes, se houver, encerra." {de} largura={400} onfecha={fecha}>{#snippet children(f)}
      <form class="pilha" onsubmit={(e) => { e.preventDefault(); void faz(async () => { if (!m.de) m.mexe(() => (m.de = sessao.hoje)); await m.faz('valer'); f(); festa.mostra('Plano valendo', nome ? `${primeiro(nome)} já pode levar no papel ou no celular` : ''); }); }}>
        <div class="dois"><label class="campo"><span>A partir de</span><input class="entrada" type="date" value={m.de || sessao.hoje} onchange={(e) => { const v = e.currentTarget.value; m.mexe(() => (m.de = v)); }} /></label><label class="campo"><span>Até, se quiser</span><input class="entrada" type="date" min={m.de || sessao.hoje} value={m.ate} onchange={(e) => { const v = e.currentTarget.value; m.mexe(() => (m.ate = v)); }} /></label></div>
        {#each avisosDaFicha as a (a.alimento + a.alergia)}<p class="aviso">{a.alimento} tem {a.por.toLowerCase()}, e a ficha diz alergia a {a.alergia.toLowerCase()}.</p>{/each}
        {#if m.refeicoes.some((r) => !r.itens.length)}<p class="aviso">Sem comida: {m.refeicoes.filter((r) => !r.itens.length).map((r) => r.nome.toLowerCase()).join(', ')}.</p>{/if}
        {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
        <button class="bt tinta todo" data-foco disabled={indo}>Passar a valer</button>
      </form>{/snippet}</Pop>
  {/if}
{/if}

<style>
  .pagina {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 16px;
  }
  h1 input {
    width: 100%;
    margin: -4px 0 -4px -8px;
    padding: 4px 8px;
    border: 1px solid transparent;
    border-radius: var(--r-p);
    background: none;
    font: inherit;
    letter-spacing: inherit;
  }
  h1 input:hover {
    background: var(--nevoa);
  }
  h1 input:focus {
    outline: none;
    border-color: var(--tinta);
    background: #fff;
  }
  .sub {
    color: var(--tinta-2);
  }
  .sub b {
    color: var(--tinta);
    font-weight: 600;
  }
  .salvo {
    margin-left: 8px;
    color: var(--tinta-3);
  }
  .sem_conexao,
  .recusado,
  .conflito {
    color: var(--atencao);
    font-weight: 600;
  }
  .acoes {
    gap: 8px;
  }
  .preso {
    position: sticky;
    top: 68px;
    z-index: 5;
    box-shadow: 0 -12px 0 #fff, 0 10px 12px -6px #fff;
  }
  .tira {
    display: none;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }
  .cq {
    width: 236px;
  }
  .cg {
    width: 76px;
  }
  .cn {
    width: 62px;
  }
  .ca {
    width: 118px;
  }
  thead th {
    height: 30px;
    padding: 0 6px;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 500;
    text-align: left;
  }
  thead th:first-child {
    padding-left: 60px;
  }
  thead .num {
    text-align: right;
  }
  .por {
    gap: 6px;
  }
  .teclas {
    margin-left: auto;
  }
  kbd {
    padding: 0 4px;
    border: 1px solid var(--linha);
    border-radius: 4px;
    background: var(--nevoa);
    font: inherit;
    font-size: 11px;
  }
  .vazia {
    display: grid;
    justify-items: start;
    gap: 8px;
    padding: 34px 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  .ori p {
    max-width: 72ch;
    margin-top: 6px;
    line-height: 1.6;
    white-space: pre-line;
  }
  .itens {
    display: grid;
    margin: -8px;
  }
  .itens button {
    min-height: var(--alvo-g);
    padding: 0 12px;
    border-radius: var(--r-p);
    text-align: left;
  }
  .itens button:hover {
    background: var(--nevoa);
  }
  .dois {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .aviso {
    padding: 9px 12px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  @media (pointer: coarse) {
    .teclas {
      display: none;
    }
  }
  @media (max-width: 760px) {
    table,
    thead {
      display: block;
    }
    thead {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
    .preso {
      position: static;
      box-shadow: none;
    }
    .tira {
      position: fixed;
      top: 54px;
      right: 0;
      left: 0;
      z-index: 6;
      display: block;
      padding: 7px 16px 9px;
      border-bottom: 1px solid var(--linha);
      background: #fff;
      color: var(--tinta-2);
      animation: surge 180ms var(--curva);
    }
    .tira b {
      color: var(--tinta);
      font-size: 16px;
    }
    .tira i {
      position: absolute;
      bottom: -1px;
      left: 0;
      height: 3px;
      background: var(--cor);
      transition: width 420ms var(--curva);
    }
    .acoes {
      width: 100%;
    }
    .acoes .tinta {
      flex: 1 1 100%;
    }
  }
</style>
