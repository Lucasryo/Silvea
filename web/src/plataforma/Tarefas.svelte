<script lang="ts">
  import { onMount, tick } from 'svelte';
  import type { ClinicaDaPlataforma } from '../gestao/tipos';
  import { pede, recado } from '../nucleo/api';
  import { avisos } from '../nucleo/avisos.svelte';
  import { uuid7 } from '../nucleo/id';
  import { alta, diaFalado, partes, somaDias } from '../nucleo/tempo';
  import { primeiro, semAcento } from '../nucleo/texto';
  import type { Dia, Id } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Calendario from '../pecas/novas/Calendario.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Segmento from '../pecas/Segmento.svelte';
  import { FUSO } from './dados';
  import { QUANDO, quandoDe, type Quando, type Tarefa } from './empresa';
  import Espera from '../pecas/novas/Espera.svelte';
  import { Fonte } from '../nucleo/fonte.svelte';
  import type { Eu } from './papel';
  import { posso } from './posso.svelte';

  /** O que a equipe combinou fazer. Escreve em cima, Enter guarda, e cada tarefa cai no dia dela. */
  const { nova, casas, eu, onclinica }: { nova: boolean; casas: ClinicaDaPlataforma[]; eu: Eu; onclinica: (id: Id) => void } = $props();
  const f = new Fonte<{ itens: Tarefa[] }>(() => '/plataforma/tarefas-da-equipe');
  const gente = new Fonte<{ itens: { id: Id; nome: string; ativo: boolean }[] }>(() => '/plataforma/equipe');
  let campo = $state<HTMLInputElement>();
  onMount(() => {
    void Promise.all([f.olha(), gente.olha()]);
    if (nova && manda) void tick().then(() => campo?.focus());
  });
  const manda = $derived(posso('equipe', 'operacao', 'clientes', 'cobranca'));
  const hoje = $derived(partes(Date.now(), FUSO).dia);
  let texto = $state('');
  let ate = $state<Dia | null>(null);
  // svelte-ignore state_referenced_locally
  let para = $state<{ id: Id; nome: string } | null>({ id: eu.id, nome: eu.nome });
  let casa = $state<{ id: Id; nome: string } | null>(null);
  let pop = $state.raw<{ q: 'dia' | 'para' | 'casa'; de: Origem; t: Tarefa | null } | null>(null);
  let de = $state<'todas' | 'minhas'>('todas');
  let feitas = $state(false);
  let acha = $state('');
  const vistas = $derived((f.v?.itens ?? []).filter((t) => de === 'todas' || t.para?.id === eu.id));
  const abertas = $derived(vistas.filter((t) => !t.feita_em).sort((a, b) => (a.ate ?? '9').localeCompare(b.ate ?? '9')));
  const prontas = $derived(vistas.filter((t) => t.feita_em).sort((a, b) => b.feita_em!.localeCompare(a.feita_em!)));
  const grupos = $derived((Object.keys(QUANDO) as Quando[]).map((q) => ({ q, l: abertas.filter((t) => quandoDe(t, hoje) === q) })).filter((g) => g.l.length));
  const ruim = (e: unknown): void => (avisos.ruim(recado(e)), void f.olha());
  const troca = (n: Tarefa): void => void (f.v = { itens: f.v!.itens.map((t) => (t.id === n.id ? n : t)) });
  async function cria(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    const t = texto.trim();
    if (t.length < 3) return;
    texto = '';
    try {
      const n = await pede<Tarefa>('POST', '/plataforma/tarefas-da-equipe', { id: uuid7(), texto: t, clinica_id: casa?.id ?? null, para: para?.id ?? null, ate }, { repete: true });
      f.v = { itens: [...(f.v?.itens ?? []), n] };
      casa = null;
      ate = null;
    } catch (x) {
      texto = t;
      ruim(x);
    }
  }
  async function muda(t: Tarefa, m: { feita?: boolean; ate?: Dia | null; para?: Id | null; clinica_id?: Id | null; texto?: string }, disse?: string): Promise<void> {
    if (m.feita !== undefined) troca({ ...t, feita_em: m.feita ? new Date().toISOString() : null });
    try {
      const n = await pede<Tarefa>('PATCH', `/plataforma/tarefas-da-equipe/${t.id}`, { versao: t.versao, ...m }, { repete: false });
      troca(n);
      if (disse) avisos.mostra(disse, m.feita ? () => void muda(n, { feita: false }) : undefined);
    } catch (e) {
      ruim(e);
    }
  }
  async function tira(t: Tarefa): Promise<void> {
    try {
      await pede('DELETE', `/plataforma/tarefas-da-equipe/${t.id}`, undefined, { repete: false });
      f.v = { itens: f.v!.itens.filter((x) => x.id !== t.id) };
      avisos.mostra('Tarefa tirada.', () => void pede<Tarefa>('POST', '/plataforma/tarefas-da-equipe', { id: uuid7(), texto: t.texto, clinica_id: t.clinica?.id ?? null, para: t.para?.id ?? null, ate: t.ate }, { repete: true }).then(f.olha, ruim));
    } catch (e) {
      ruim(e);
    }
  }
  function escolhe(fecha: () => void, m: { ate: Dia | null } | { para: typeof para } | { casa: typeof casa }): void {
    const t = pop?.t;
    fecha();
    acha = '';
    if ('ate' in m) t ? void muda(t, { ate: m.ate }) : (ate = m.ate);
    else if ('para' in m) t ? void muda(t, { para: m.para?.id ?? null }) : (para = m.para);
    else casa = m.casa;
  }
  const dia = (d: Dia): string => alta(diaFalado(d, hoje));
  const abre = (q: 'dia' | 'para' | 'casa', t: Tarefa | null) => (e: Event): void => void (pop = { q, t, de: origemDe(e) });
</script>

<Faixa><Segmento nome="De quem" opcoes={[{ v: 'todas', t: 'De todos' }, { v: 'minhas', t: 'Minhas' }]} valor={de} onmuda={(x) => (de = x)} /><span class="cresce"></span>{#if prontas.length}<button class="bt solto" aria-pressed={feitas} onclick={() => (feitas = !feitas)}>{feitas ? 'Esconder as feitas' : prontas.length === 1 ? 'Ver a que foi feita' : `Ver as ${prontas.length} feitas`}</button>{/if}</Faixa>
<div class="pagina-p tudo">
  {#if manda}<form class="nova" onsubmit={cria}><input bind:this={campo} bind:value={texto} maxlength="300" aria-label="Nova tarefa" placeholder="O que precisa ser feito" /><div class="linha quebra"><button type="button" class="bt solto" onclick={abre('dia', null)}>{ate ? dia(ate) : 'Sem dia'}</button><button type="button" class="bt solto" onclick={abre('para', null)}>{para ? (para.id === eu.id ? 'Para mim' : `Para ${primeiro(para.nome)}`) : 'Sem dono'}</button><button type="button" class="bt solto" onclick={abre('casa', null)}>{casa?.nome ?? 'Sem clínica'}</button><span class="cresce"></span><button class="bt tinta" disabled={texto.trim().length < 3}>Guardar</button></div></form>{/if}
  <Espera {f} n={6} />
  {#snippet uma(t: Tarefa)}<li class={{ feita: t.feita_em }}><label class="caixa"><input type="checkbox" checked={!!t.feita_em} disabled={!manda} aria-label="Feita: {t.texto}" onchange={(e) => muda(t, { feita: e.currentTarget.checked }, e.currentTarget.checked ? 'Feita.' : undefined)} /></label><span class="cresce"><span class="txt">{t.texto}</span>{#if t.clinica}<button class="da" onclick={() => onclinica(t.clinica!.id)}>{t.clinica.nome}</button>{/if}</span>{#if manda}<button class="bt solto quando" aria-label="Dia: {t.ate ? dia(t.ate) : 'sem dia'}. Mudar" onclick={abre('dia', t)}>{t.ate ? dia(t.ate) : 'Marcar dia'}</button><button class="bt solto quem" aria-label="De quem é: {t.para?.nome ?? 'ninguém'}. Mudar" onclick={abre('para', t)}>{t.para ? (t.para.id === eu.id ? 'Você' : primeiro(t.para.nome)) : 'Ninguém'}</button><button class="bt solto tira" onclick={() => tira(t)}>Tirar</button>{:else}<span class="apoio">{t.ate ? dia(t.ate) : ''}{t.para ? `, ${t.para.nome}` : ''}</span>{/if}</li>{/snippet}
  {#each grupos as g (g.q)}<section class={g.q}><h2>{QUANDO[g.q]} <span>{g.l.length}</span></h2><ul>{#each g.l as t (t.id)}{@render uma(t)}{/each}</ul></section>{/each}
  {#if f.v && !abertas.length}<p class="limpo">{de === 'minhas' ? 'Nada com você.' : 'Nada pendente.'} <span class="apoio">Escreva em cima o que a equipe precisa lembrar.</span></p>{/if}
  {#if feitas && prontas.length}<section class="surge"><h2>Feitas</h2><ul>{#each prontas as t (t.id)}{@render uma(t)}{/each}</ul></section>{/if}
</div>
{#if pop?.q === 'dia'}{const p = $derived(pop!)}<Pop titulo="Até que dia" de={p.de} largura={300} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="linha quebra atalhos">{#each [['Hoje', hoje], ['Amanhã', somaDias(hoje, 1)], ['Em uma semana', somaDias(hoje, 7)], ['Sem dia', null]] as [t, d] (t)}<button class="pilula" aria-pressed={(p.t ? p.t.ate : ate) === d} onclick={() => escolhe(fecha, { ate: d ?? null })}>{t}</button>{/each}</div><Calendario dia={p.t ? p.t.ate : ate} onescolhe={(d) => escolhe(fecha, { ate: d })} />{/snippet}</Pop>
{:else if pop?.q === 'para'}{const p = $derived(pop!)}<Pop titulo="De quem é" de={p.de} largura={280} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="lista">{#each (gente.v?.itens ?? []).filter((x) => x.ativo) as x, i (x.id)}<button data-foco={i === 0 || undefined} aria-pressed={(p.t ? p.t.para?.id : para?.id) === x.id} onclick={() => escolhe(fecha, { para: { id: x.id, nome: x.nome } })}>{x.nome}</button>{/each}<button onclick={() => escolhe(fecha, { para: null })}>Ninguém ainda</button></div>{/snippet}</Pop>
{:else if pop}<Pop titulo="Sobre qual clínica" de={pop.de} largura={300} onfecha={() => (pop = null)}>{#snippet children(fecha)}<input class="entrada" aria-label="Nome da clínica" placeholder="Nome da clínica" data-foco bind:value={acha} /><div class="lista">{#each casas.filter((c) => semAcento(c.nome).includes(semAcento(acha.trim()))).slice(0, 7) as c (c.id)}<button onclick={() => escolhe(fecha, { casa: { id: c.id, nome: c.nome } })}>{c.nome}</button>{/each}<button onclick={() => escolhe(fecha, { casa: null })}>Nenhuma</button></div>{/snippet}</Pop>{/if}

<style>
  .tudo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 26px;
    max-width: 900px;
  }
  .nova {
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
  }
  .nova:focus-within {
    border-color: var(--tinta-2);
  }
  .nova input {
    width: 100%;
    min-height: 44px;
    padding: 14px 16px 6px;
    border: 0;
    outline: 0;
    background: none;
    font-size: 16px;
  }
  .nova .linha {
    gap: 2px;
    padding: 6px 8px 8px 6px;
  }
  h2 {
    padding-bottom: 6px;
    border-bottom: 1px solid var(--linha);
    font-size: 14px;
    font-weight: 600;
  }
  h2 span {
    margin-left: 4px;
    color: var(--tinta-2);
    font-weight: 400;
  }
  .atrasada h2 {
    color: var(--critico);
  }
  li {
    display: flex;
    align-items: center;
    gap: 4px;
    min-height: 48px;
    border-bottom: 1px solid var(--linha);
  }
  .caixa {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    margin-left: -13px;
    margin-right: -5px;
    cursor: pointer;
  }
  .caixa input {
    width: 18px;
    height: 18px;
    accent-color: var(--cor);
  }
  .txt {
    display: block;
    line-height: 1.4;
  }
  .da {
    margin-block: -8px;
    padding-block: 8px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .da:hover {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-underline-offset: 3px;
  }
  .feita .txt {
    color: var(--tinta-2);
    text-decoration: line-through;
  }
  .quando,
  .quem {
    color: var(--tinta-2);
  }
  .tira {
    color: var(--tinta-2);
    opacity: 0;
  }
  li:hover .tira,
  .tira:focus-visible {
    opacity: 1;
  }
  .limpo {
    font-size: 17px;
    font-weight: 600;
  }
  .limpo span {
    font-weight: 400;
  }
  .atalhos {
    gap: 6px;
    margin-bottom: 12px;
  }
  .lista {
    display: grid;
    margin: 4px -8px 0;
  }
  .lista button {
    min-height: max(38px, var(--alvo));
    padding: 4px 10px;
    border-radius: var(--r);
  }
  .lista button:hover {
    background: var(--bandeja);
  }
  .lista [aria-pressed='true'] {
    background: var(--suave);
    font-weight: 600;
  }
  @media (pointer: coarse) {
    .tira {
      opacity: 1;
    }
  }
  @media (max-width: 560px) {
    li {
      flex-wrap: wrap;
      padding-block: 6px;
    }
    li > .cresce {
      flex-basis: calc(100% - 40px);
    }
    .quando {
      margin-left: 20px;
    }
  }
  /* No dedo a área de toque cresce e a linha fica do mesmo tamanho. */
  @media (pointer: coarse) {
    .da {
      margin-block: -12px;
      padding-block: 12px;
    }
  }
</style>
