<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { cnpj } from '../../cadastro/campos';
  import { vigia } from '../../dinheiro/fonte.svelte';
  import { busca as com, le, recado } from '../../nucleo/api';
  import { rota } from '../../nucleo/rota.svelte';
  import { sessao } from '../../nucleo/sessao.svelte';
  import { diaCheio, diaCurto } from '../../nucleo/tempo';
  import type { Id } from '../../nucleo/tipos';
  import { telefone } from '../../pacientes/diz';
  import Icone from '../../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../../pecas/lugar';
  import Faixa from '../../pecas/novas/Faixa.svelte';
  import Osso from '../../pecas/novas/Osso.svelte';
  import Segmento from '../../pecas/Segmento.svelte';
  import { desfazVez } from '../nutricao/volta';
  import { escreve } from '../numero';
  import { faltaOuFaz } from '../tempo';
  import Prazos from './Prazos.svelte';
  import { gente, pct } from './regra';
  import { TIPOS, type Empresa, type Pendencia, type VisitaCurta } from './tipos';

  /** Uma empresa: o que ela ainda deve, e as visitas em degraus, para ver se está melhorando. */
  const { id }: { id: Id } = $props();
  let e = $state.raw<Empresa | null>(null);
  let visitas = $state.raw<VisitaCurta[]>([]);
  let antigas = $state<string | null>(null);
  let p = $state.raw<Pendencia[]>([]);
  let cursor = $state<string | null>(null);
  let quais = $state<Pendencia['situacao']>('aberta');
  let erro = $state('');
  let pop = $state.raw<{ q: 'muda' | 'visita' | 'nova'; de: Origem } | { q: 'pend'; p: Pendencia; de: Origem } | null>(null);
  let n = 0;
  const pend = (c: string | null): Promise<{ itens: Pendencia[]; cursor: string | null }> => le(`/empresas/pendencias${com({ empresa_id: id, situacao: quais, cursor: c })}`);
  async function busca(): Promise<void> {
    const v = ++n;
    try {
      const [a, b, c] = await Promise.all([le<Empresa>(`/empresas/${id}`), le<{ itens: VisitaCurta[]; cursor: string | null }>(`/empresas/${id}/visitas`), pend(null)]);
      if (v !== n) return;
      e = a;
      visitas = b.itens;
      antigas = b.cursor;
      p = c.itens;
      cursor = c.cursor;
      erro = '';
    } catch (x) {
      if (v === n) erro = recado(x);
    }
  }
  async function mais(o: 'visitas' | 'pend'): Promise<void> {
    try {
      if (o === 'pend') {
        const r = await pend(cursor);
        p = [...p, ...r.itens];
        cursor = r.cursor;
      } else {
        const r = await le<{ itens: VisitaCurta[]; cursor: string | null }>(`/empresas/${id}/visitas${com({ cursor: antigas })}`);
        visitas = [...visitas, ...r.itens];
        antigas = r.cursor;
      }
    } catch (x) {
      erro = recado(x);
    }
  }
  onMount(() => {
    void busca();
    return vigia(['empresa'], () => void busca());
  });
  $effect(() => {
    if (desfazVez()) untrack(() => void busca());
  });
  const meio = $derived(visitas.find((v) => v.situacao === 'rascunho'));
  /** Da mais velha para a mais nova: o olho lê o tempo da esquerda para a direita. */
  const degraus = $derived([...visitas].reverse());
  const fechadas = $derived(visitas.filter((v) => v.situacao === 'fechada' && v.conforme_pct !== null));
  const compara = $derived.by(() => {
    const [a, b] = fechadas;
    if (!a || !b || a.roteiro !== b.roteiro) return '';
    const d = Math.round(a.conforme_pct! - b.conforme_pct!);
    return d ? `${Math.abs(d)} ${Math.abs(d) === 1 ? 'ponto' : 'pontos'} ${d > 0 ? 'melhor' : 'pior'} que na visita anterior` : 'Igual à visita anterior';
  });
  const mudou = (x: Pendencia): void => {
    p = p.some((y) => y.id === x.id) ? p.map((y) => (y.id === x.id ? x : y)).filter((y) => y.situacao === quais) : x.situacao === quais ? [...p, x] : p;
    void busca();
  };
  /** O degrau novo aparece, mesmo com a escada comprida. */
  const noFim = (no: HTMLElement): void => { $effect(() => { void degraus.length; no.scrollLeft = no.scrollWidth; }); };
</script>

<Faixa>
  <button class="bt solto volta" onclick={() => rota.vai('/empresas')}><Icone nome="esq" />Empresas</button>
  <span class="cresce"></span>
  {#if e?.situacao === 'ativa'}
    <button class="bt" onclick={(x) => (pop = { q: 'nova', de: origemDe(x) })}>Anotar o que falta</button>
    {#if meio}<button class="bt tinta" onclick={() => rota.vai(`/empresas/visitas/${meio!.id}`)}>Continuar a visita</button>{:else}<button class="bt tinta" onclick={(x) => (pop = { q: 'visita', de: origemDe(x) })}>Nova visita</button>{/if}
  {/if}
</Faixa>
<div class="pagina pilha">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p>{/if}
  {#if !e}{#if !erro}<Osso n={6} alto={52} />{/if}
  {:else}
    <header class="cab">
      <div class="cresce"><h1>{e.nome}</h1>
        <p class="apoio">{[TIPOS[e.tipo], e.responsavel_tecnica ? 'você é a responsável técnica' : '', e.horas_mes ? `${escreve(e.horas_mes, 1)} horas por mês` : '', e.cnpj ? `CNPJ ${cnpj(e.cnpj)}` : ''].filter(Boolean).join(', ')}</p>
        <p class="fala">{#if e.contato}<span>{e.contato}</span>{/if}{#if e.telefone}<a href="tel:{e.telefone.replace(/[^\d+]/g, '')}">{telefone(e.telefone)}</a>{/if}{#if e.email}<a href="mailto:{e.email}">{e.email}</a>{/if}{#if e.endereco}<a href="https://www.google.com/maps/search/?api=1&query={encodeURIComponent(e.endereco)}" target="_blank" rel="noopener noreferrer">{e.endereco}</a>{/if}</p></div>
      {#if e.situacao === 'encerrada'}<span class="etiqueta">Encerrada</span>{/if}
      <button class="bt solto" onclick={(x) => (pop = { q: 'muda', de: origemDe(x) })}>Mudar</button>
    </header>
    <div class="par">
      <section>
        <header class="linha larga alto"><h2>{quais === 'aberta' ? 'O que falta acertar' : 'O que já foi acertado'}</h2><Segmento nome="Quais" opcoes={[{ v: 'aberta', t: 'Falta' }, { v: 'resolvida', t: 'Acertado' }]} valor={quais} onmuda={(v) => { quais = v; p = []; void busca(); }} /></header>
        {#if quais === 'aberta'}<Prazos itens={p} comEmpresa={false} onabre={(x, de) => (pop = { q: 'pend', p: x, de })} onmudou={mudou} />
        {:else}<ul class="feitas">{#each p as x (x.id)}<li><button onclick={(ev) => (pop = { q: 'pend', p: x, de: origemDe(ev) })}><b>{x.texto}</b><small>{x.quem}{x.resolvida_em ? `, acertado em ${diaCheio(x.resolvida_em.slice(0, 10))}` : ''}</small></button></li>{:else}<p class="apoio">Nada acertado ainda.</p>{/each}</ul>{/if}
        {#if cursor}<button class="bt" onclick={() => mais('pend')}>Mostrar mais</button>{/if}
      </section>
      <section class="bandeja" aria-label="Visitas">
        <header><span class="cresce">Visitas</span>{#if compara}{compara}{/if}</header>
        <div class="miolo">
          {#if !visitas.length}<p class="apoio">A primeira visita aparece aqui, com quanto estava certo. Da segunda em diante dá para ver se melhorou.</p>
          {:else}
            <div class="escada" {@attach noFim}>
              {#if antigas}<button class="bt solto" onclick={() => mais('visitas')}>Mais antigas</button>{/if}
              {#each degraus as v, i (v.id)}
                <button class={['degrau sobe', { meio: v.situacao === 'rascunho' }]} style:--i={i} onclick={() => rota.vai(`/empresas/visitas/${v.id}`)} aria-label="Visita de {diaCheio(v.dia)}, {v.situacao === 'rascunho' ? 'no meio' : v.conforme_pct === null ? 'fechada' : `${pct(v.conforme_pct)} certo`}">
                  <b>{v.situacao === 'rascunho' ? 'No meio' : pct(v.conforme_pct) || 'Sem conta'}</b><i style:--h={Math.max(3, v.conforme_pct ?? 0) / 100}></i><small>{diaCurto(v.dia)}{#if v.situacao === 'fechada' && v.sem_resposta}<br />{v.sem_resposta} sem ver{/if}</small>
                </button>
              {/each}
            </div>
            <p class="miudo">Quanto estava certo em cada visita. Toque para abrir.{#if fechadas[0]}{' '}A última fechada foi {faltaOuFaz(fechadas[0].dia, sessao.hoje)}.{/if}</p>
          {/if}
        </div>
      </section>
    </div>
  {/if}
</div>

{#if e && pop?.q === 'muda'}{#await import('./PopEmpresa.svelte') then { default: PopEmpresa }}{#if pop}<PopEmpresa e={e!} de={pop.de} onfecha={() => (pop = null)} onpronto={(x) => (e = x)} />{/if}{/await}
{:else if e && pop?.q === 'visita'}{#await import('./PopComeca.svelte') then { default: PopComeca }}{#if pop}<PopComeca e={e!} de={pop.de} onfecha={() => (pop = null)} />{/if}{/await}
{:else if e && (pop?.q === 'pend' || pop?.q === 'nova')}{#await import('./PopPendencia.svelte') then { default: PopPendencia }}{#if pop}<PopPendencia p={pop.q === 'pend' ? pop.p : null} empresa={e!} nomes={gente({}, p, [e!.contato])} de={pop.de} onfecha={() => (pop = null)} onpronto={mudou} />{/if}{/await}{/if}

<style>
  .volta {
    justify-content: flex-start;
    margin-left: -12px;
    padding-left: 6px;
  }
  .pilha {
    gap: 20px;
  }
  .cab {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }
  .fala {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 18px;
    margin-top: 4px;
    font-size: 13px;
  }
  .fala a {
    display: inline-flex;
    align-items: center;
    min-height: var(--alvo);
    margin-block: -4px;
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-underline-offset: 3px;
  }
  .par {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 0.8fr);
    gap: 32px;
    align-items: start;
  }
  .alto {
    margin-bottom: 8px;
  }
  .escada {
    position: relative;
    display: flex;
    align-items: flex-end;
    gap: 6px;
    height: 200px;
    margin-bottom: 10px;
    overflow-x: auto;
    scrollbar-width: thin;
  }
  .degrau {
    display: flex;
    flex: 1 0 58px;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
    gap: 5px;
    max-width: 92px;
    height: 100%;
    border-radius: var(--r-p);
  }
  .degrau:hover {
    background: var(--nevoa);
  }
  .degrau b {
    font-weight: 600;
    font-size: 13px;
  }
  .degrau i {
    width: 100%;
    height: calc((100% - 50px) * var(--h));
    border-radius: 5px 5px 2px 2px;
    background: var(--linha-forte);
    flex: none;
    transform-origin: bottom;
  }
  .degrau:has(+ .meio) i,
  .degrau:last-child:not(.meio) i {
    background: var(--feito);
  }
  .meio i {
    border: 1.5px dashed var(--cor-funda);
    background: var(--suave);
  }
  .degrau small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  .feitas li {
    border-bottom: 1px solid var(--linha);
  }
  .feitas button {
    width: 100%;
    min-height: 48px;
    padding: 8px 4px;
  }
  .feitas b {
    display: block;
    font-weight: 550;
  }
  .feitas small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  @media (max-width: 1100px) {
    .par {
      grid-template-columns: minmax(0, 1fr);
      gap: 24px;
    }
  }
</style>
