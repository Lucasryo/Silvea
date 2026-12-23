<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { esperando } from '../areas/empresas/cofre';
  import Prazos from '../areas/empresas/Prazos.svelte';
  import { emOrdem, pct } from '../areas/empresas/regra';
  import { TIPOS, type Empresa, type Pendencia } from '../areas/empresas/tipos';
  import { desfazVez } from '../areas/nutricao/volta';
  import { faltaOuFaz } from '../areas/tempo';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { busca as com, le, recado } from '../nucleo/api';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural } from '../nucleo/texto';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Abas from '../pecas/novas/Abas.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';

  /** As empresas que a pessoa visita, a que está devendo primeiro, e tudo que falta acertar numa linha do tempo só. */
  const id = $derived(rota.pedacos[1]);
  const visita = $derived(id === 'visitas' ? rota.pedacos[2] : undefined);
  let l = $state.raw<Empresa[] | null>(null);
  let p = $state.raw<Pendencia[]>([]);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let fim = $state(false);
  let ver = $state<'empresas' | 'prazos'>('empresas');
  let paradas = $state.raw(esperando());
  let pop = $state.raw<{ q: 'nova'; de: Origem } | { q: 'visita'; e: Empresa; de: Origem } | { q: 'pend'; p: Pendencia; de: Origem } | null>(null);
  let n = 0;
  async function busca(mais = false): Promise<void> {
    const v = ++n;
    try {
      const pag = (c: string | null): Promise<{ itens: Pendencia[]; cursor: string | null }> => le(`/empresas/pendencias${com({ cursor: c })}`);
      const [e, q] = await Promise.all([le<{ itens: Empresa[] }>('/empresas'), pag(mais ? cursor : null)]);
      if (v !== n) return;
      l = emOrdem(e.itens);
      p = mais ? [...p, ...q.itens] : q.itens;
      cursor = q.cursor;
      erro = '';
    } catch (x) {
      if (v === n) erro = recado(x);
    }
    paradas = esperando();
  }
  $effect(() => {
    void desfazVez();
    if (!id) untrack(() => void busca());
  });
  onMount(() => {
    // Na cozinha pode não haver rede: o que a visita usa já desce agora, com a lista na tela.
    const t = setTimeout(() => void Promise.allSettled([import('../areas/empresas/Visita.svelte'), import('../areas/empresas/PopComeca.svelte'), import('../areas/empresas/PopFechar.svelte'), import('../areas/empresas/Fechada.svelte')]), 600);
    const larga = vigia(['empresa'], () => void (id || busca()));
    return () => {
      clearTimeout(t);
      larga();
    };
  });
  const vistas = $derived((l ?? []).filter((e) => (e.situacao === 'encerrada') === fim));
  const temFim = $derived((l ?? []).some((e) => e.situacao === 'encerrada'));
  const vencidas = $derived((l ?? []).reduce((a, e) => a + (e.situacao === 'ativa' ? e.vencidas : 0), 0));
  const mudou = (x: Pendencia): void => {
    p = x.situacao === 'aberta' ? p.map((y) => (y.id === x.id ? x : y)) : p.filter((y) => y.id !== x.id);
    void busca();
  };
  const abre = (e: Empresa): void => rota.vai(`/empresas/${e.id}`);
  const vai = (e: Empresa, ev: Event): void => {
    if (e.ultima_visita?.situacao === 'rascunho') rota.vai(`/empresas/visitas/${e.ultima_visita.id}`);
    else pop = { q: 'visita', e, de: origemDe(ev) };
  };
</script>

{#if visita}{#await import('../areas/empresas/Visita.svelte') then { default: Visita }}{#key visita}<Visita id={visita} />{/key}{:catch}<div class="pagina"><p class="erro" role="alert">A internet caiu antes de a visita abrir. O que você respondeu está guardado neste aparelho. <button class="bt link" onclick={() => location.reload()}>Tentar de novo</button></p></div>{/await}
{:else if id}{#await import('../areas/empresas/Empresa.svelte') then { default: Uma }}{#key id}<Uma {id} />{/key}{/await}
{:else}
  <h1 class="so-leitor">Empresas</h1>
  <Faixa>
    {#if l?.length}<div class="partes"><Abas nome="Ver" opcoes={[{ v: 'empresas', t: 'Empresas' }, { v: 'prazos', t: 'O que falta', n: vencidas || undefined }]} valor={ver} onmuda={(v) => (ver = v)} naFaixa /></div>{/if}
    {#if temFim}<button class="pilula" aria-pressed={fim} onclick={() => (fim = !fim)}>Encerradas</button>{/if}
    <span class="cresce"></span>
    {#if l?.length}<button class="bt tinta" onclick={(e) => (pop = { q: 'nova', de: origemDe(e) })}>Nova empresa</button>{/if}
  </Faixa>
  <div class="pagina pilha">
    {#each paradas as g (g.v.id)}<p class="parada"><span class="cresce"><b>{g.v.empresa.nome}</b>: a visita tem respostas neste aparelho que ainda não subiram.</span><a class="bt" href="/empresas/visitas/{g.v.id}" {@attach liga}>Abrir a visita</a></p>{/each}
    {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
    {#if !l}{#if !erro}<Osso n={6} alto={56} />{/if}
    {:else if !l.length}
      <div class="vazia"><h2>Aqui ficam os lugares que você visita</h2><p class="apoio">Restaurante, indústria, escola. Você faz a visita pelo celular, o relatório sai pronto e o que ficou para acertar aparece por prazo, de todas as empresas juntas.</p><button class="bt tinta" onclick={(e) => (pop = { q: 'nova', de: origemDe(e) })}>Cadastrar a primeira empresa</button></div>
    {:else}
      <div class={['par', ver]}>
        <section class="casas">
          {#if !vistas.length}<p class="apoio">{fim ? 'Nenhuma empresa encerrada.' : 'Nenhuma empresa ativa.'}</p>
          {:else}<Tabela nome="Empresas" vez={vistas}>
            {#snippet alto()}<th>Empresa</th><th>Falta acertar</th><th class="larga">Última visita</th><th></th>{/snippet}
            {#snippet linhas()}
              {#each vistas as e (e.id)}
                {const u = $derived(e.ultima_visita)}
                <tr class="toca" data-id={e.id} onclick={naLinha(() => abre(e))}>
                  <td class="um"><button class="nome" onclick={() => abre(e)}>{e.nome}<small>{[TIPOS[e.tipo], e.contato].filter(Boolean).join(', ')}</small></button></td>
                  <td class="tres">{#if e.vencidas}<span class="etiqueta critico">{plural(e.vencidas, 'vencida', 'vencidas')}</span>{/if}{#if e.abertas - e.vencidas}<span class="prazo">{e.abertas - e.vencidas} no prazo</span>{:else if !e.abertas}<span class="prazo">Nada</span>{/if}</td>
                  <td class="larga">{#if !u}<span class="vago">nenhuma ainda</span>{:else if u.situacao === 'rascunho'}<span class="etiqueta cor">No meio, de {faltaOuFaz(u.dia, sessao.hoje)}</span>{:else}{faltaOuFaz(u.dia, sessao.hoje)}{#if u.conforme_pct !== null}<small class="pct">{pct(u.conforme_pct)} certo{u.sem_resposta ? `, ${u.sem_resposta} sem ver` : ''}</small>{/if}{/if}</td>
                  <td class="acao dois">{#if e.situacao === 'ativa'}<button class="bt" aria-label="{u?.situacao === 'rascunho' ? 'Continuar a visita em' : 'Visitar'} {e.nome}" onclick={(ev) => vai(e, ev)}>{u?.situacao === 'rascunho' ? 'Continuar' : 'Visitar'}</button>{/if}</td>
                </tr>
              {/each}
            {/snippet}
          </Tabela>{/if}
        </section>
        <section class="linha-do-tempo" aria-labelledby="falta-tudo">
          <h2 id="falta-tudo">O que falta acertar</h2>
          <Prazos itens={p} onabre={(x, de) => (pop = { q: 'pend', p: x, de })} onmudou={mudou} />
          {#if cursor}<button class="bt" onclick={() => busca(true)}>Mostrar mais prazos</button>{/if}
        </section>
      </div>
    {/if}
  </div>
{/if}

{#if pop?.q === 'nova'}{#await import('../areas/empresas/PopEmpresa.svelte') then { default: PopEmpresa }}{#if pop}<PopEmpresa de={pop.de} onfecha={() => (pop = null)} onpronto={abre} />{/if}{/await}
{:else if pop?.q === 'visita'}{#await import('../areas/empresas/PopComeca.svelte') then { default: PopComeca }}{#if pop?.q === 'visita'}<PopComeca e={pop.e} de={pop.de} onfecha={() => (pop = null)} />{/if}{/await}
{:else if pop?.q === 'pend'}{#await import('../areas/empresas/PopPendencia.svelte') then { default: PopPendencia }}{#if pop?.q === 'pend'}<PopPendencia p={pop.p} empresa={pop.p.empresa} de={pop.de} onfecha={() => (pop = null)} onpronto={mudou} />{/if}{/await}{/if}

<style>
  .par {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 0.86fr);
    gap: 32px;
    align-items: start;
  }
  h2 {
    margin-bottom: 8px;
  }
  /* Lado a lado cabem os dois. Mais estreito, as abas escolhem. */
  @media (min-width: 1181px) {
    .partes {
      display: none;
    }
  }
  @media (max-width: 1180px) {
    .par {
      grid-template-columns: minmax(0, 1fr);
    }
    .par.empresas .linha-do-tempo,
    .par.prazos .casas {
      display: none;
    }
    .linha-do-tempo h2 {
      display: none;
    }
  }
  .nome {
    text-align: left;
  }
  .nome small,
  .pct {
    display: block;
    overflow: hidden;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 400;
    text-overflow: ellipsis;
  }
  .prazo {
    color: var(--tinta-2);
  }
  .etiqueta + .prazo {
    margin-left: 8px;
  }
  .vago {
    color: var(--tinta-3);
  }
  .casas :global(.larga) {
    display: table-cell;
  }
  @media (max-width: 760px) {
    .casas :global(td.larga) {
      display: block;
      grid-area: 3 / 2 / 4 / -1;
      margin-left: 2px;
      color: var(--tinta-2);
      font-size: 13px;
    }
    .casas :global(td.acao) {
      grid-row: 1 / 3;
    }
    .pct {
      display: inline;
    }
    .pct::before {
      content: ', ';
    }
  }
  .parada {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 8px 8px 14px;
    border-radius: var(--r);
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .parada b {
    font-weight: 600;
  }
  .parada .bt {
    flex: none;
    color: var(--tinta);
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
</style>
