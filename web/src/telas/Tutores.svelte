<script lang="ts">
  import { onMount } from 'svelte';
  import DoTutor from '../areas/animal/DoTutor.svelte';
  import NovoAnimal from '../areas/animal/NovoAnimal.svelte';
  import { especie } from '../areas/dados';
  import type { Especie, Tutor, TutorCurto } from '../areas/tipos';
  import { zap } from '../comercial/regra';
  import { vigia } from '../dinheiro/fonte.svelte';
  import { busca as com, le, recado } from '../nucleo/api';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { plural, semAcento } from '../nucleo/texto';
  import type { Id } from '../nucleo/tipos';
  import { telefone } from '../pacientes/diz';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Acha from '../pecas/novas/Acha.svelte';
  import Faixa from '../pecas/novas/Faixa.svelte';
  import { naLinha } from '../pecas/novas/linha';
  import Osso from '../pecas/novas/Osso.svelte';
  import Tabela from '../pecas/novas/Tabela.svelte';
  import Pop from '../pecas/Pop.svelte';

  /** Quem cuida dos animais. O telefone toca, a pessoa diz o nome dela ou o do bicho, e a linha é a mesma. */
  interface Linha extends TutorCurto { animais: Tutor['animais'] }
  interface Pagina { itens: Tutor[]; cursor: string | null }
  const CABEM = 5;
  const edita = sessao.pode('EditarPaciente');
  let texto = $state('');
  let l = $state.raw<Linha[] | null>(null);
  /** Quem veio pelo nome do animal, e não pelo dele. Aqui a linha só traz o animal achado. */
  let peloBicho = $state.raw<Linha[]>([]);
  let cursor = $state<string | null>(null);
  let erro = $state('');
  let indo = $state(false);
  let vez = $state('');
  let n = 0;

  /** A busca de tutores só olha para o nome, o telefone e o CPF dele. O nome do animal sai da busca de pacientes. */
  async function donosDe(q: string, fora: Set<Id>): Promise<Linha[]> {
    if (q.length < 2 || /\d/.test(q)) return [];
    const palavras = semAcento(q).split(/\s+/);
    const achados = (await le<{ itens: { id: Id; nome: string }[] }>(`/pacientes${com({ busca: q })}`)).itens.filter((p) => semAcento(p.nome).split(/\s+/).some((x) => palavras.some((w) => x.startsWith(w)))).slice(0, 60);
    if (!achados.length) return [];
    const r = await le<{ itens: { paciente_id: Id; especie: Especie; tutor: TutorCurto }[] }>(`/animais?ids=${achados.map((p) => p.id).join(',')}`);
    const m = new Map<Id, Linha>();
    for (const a of r.itens) {
      if (fora.has(a.tutor.id)) continue;
      const t = m.get(a.tutor.id) ?? { ...a.tutor, animais: [] };
      t.animais.push({ id: a.paciente_id, nome: achados.find((p) => p.id === a.paciente_id)!.nome, especie: a.especie });
      m.set(t.id, t);
    }
    return [...m.values()].sort((a, b) => a.nome.localeCompare(b.nome, 'pt'));
  }
  async function busca(mais = false): Promise<void> {
    const v = ++n, q = texto.trim();
    indo = true;
    try {
      const r = await le<Pagina>(`/tutores${com({ busca: q, cursor: mais ? cursor : null })}`);
      const itens = mais ? [...(l ?? []), ...r.itens] : r.itens;
      const bichos = await donosDe(q, new Set(itens.map((t) => t.id)));
      if (v !== n) return;
      l = itens;
      peloBicho = bichos;
      cursor = r.cursor;
      erro = '';
      vez = q;
    } catch (e) {
      if (v === n) erro = recado(e);
    }
    if (v === n) indo = false;
  }
  let t: ReturnType<typeof setTimeout>;
  let primeira = true;
  $effect(() => {
    void texto;
    if (primeira) return void (primeira = false);
    clearTimeout(t);
    t = setTimeout(() => void busca(), 180);
    return () => clearTimeout(t);
  });
  onMount(() => {
    void busca();
    // Com mais páginas abertas, a mudança de outra tela não joga a pessoa de volta para o começo.
    return vigia(['tutor', 'paciente'], () => { if ((l?.length ?? 0) <= 30) void busca(); if (pop?.q === 'tutor') void traz(pop.id); });
  });

  let pop = $state.raw<{ q: 'tutor'; id: Id; nome: string; de: Origem } | { q: 'novo'; de: Origem } | null>(null);
  let dele = $state.raw<Tutor | null>(null);
  let erroDele = $state('');
  /** O que a gaveta mostra. `muda` guarda o tutor como estava ao abrir: outra tela não troca a versão embaixo de quem escreve. */
  let modo = $state.raw<{ q: 've' } | { q: 'muda' | 'animal'; t: Tutor }>({ q: 've' });
  async function traz(id: Id): Promise<void> {
    try {
      const r = await le<Tutor>(`/tutores/${id}`);
      if (pop?.q !== 'tutor' || pop.id !== id) return;
      dele = r;
      erroDele = '';
      l = l?.map((x) => (x.id === id ? r : x)) ?? null;
    } catch (e) {
      erroDele = recado(e);
    }
  }
  function abre(x: Linha, e: Event): void {
    dele = (l as Tutor[] | null)?.find((y) => y.id === x.id) ?? null;
    erroDele = '';
    modo = { q: 've' };
    pop = { q: 'tutor', id: x.id, nome: x.nome, de: origemDe(e) };
    void traz(x.id);
  }
  function volta(): void {
    modo = { q: 've' };
    if (pop?.q === 'tutor') void traz(pop.id);
  }
</script>

{#snippet linha(x: Linha)}
  <tr class="toca" data-id={x.id} onclick={naLinha((e) => abre(x, e))}>
    <td class="um"><button class="nome" onclick={(e) => abre(x, e)}>{x.nome}</button></td>
    <td class={['tres', { falta: !x.telefone }]}>{x.telefone ? telefone(x.telefone) : 'Sem telefone'}</td>
    <td class="inteira"><div class="bichos">
      {#each x.animais.slice(0, CABEM) as a (a.id)}<a class="bicho" href="/pacientes/{a.id}" {@attach liga}>{a.nome}<small>{especie(a.especie).toLowerCase()}{a.obito ? ', morreu' : ''}</small></a>
      {:else}<span class="apoio">Nenhum animal ainda</span>{/each}
      {#if x.animais.length > CABEM}<button class="bicho resto" onclick={(e) => abre(x, e)}>mais {x.animais.length - CABEM}</button>{/if}
    </div></td>
  </tr>
{/snippet}

<h1 class="so-leitor">Tutores</h1>
<Faixa>
  <Acha bind:valor={texto} nome="Procurar tutor ou animal" dica="Tutor ou animal" />
  <span class="cresce"></span>
  {#if edita}<button class="bt tinta" onclick={(e) => (pop = { q: 'novo', de: origemDe(e) })}>Novo animal</button>{/if}
</Faixa>
<div class="pagina pilha">
  {#if erro}<p class="erro" role="alert">{erro} <button class="bt link" onclick={() => busca()}>Tentar de novo</button></p>{/if}
  {#if !l}{#if !erro}<Osso n={8} alto={48} />{/if}
  {:else if !l.length && !peloBicho.length}
    <div class="vazia">
      {#if vez}<h2>Ninguém com "{vez}"</h2><p class="apoio">Vale o nome do tutor, o do animal ou o telefone. O começo da palavra basta.</p>
      {:else}<h2>Aqui ficam os tutores</h2><p class="apoio">O tutor entra junto com o primeiro animal dele. Depois disso, o telefone e o endereço valem para todos os que ele trouxer.</p>{#if edita}<button class="bt" onclick={(e) => (pop = { q: 'novo', de: origemDe(e) })}>Cadastrar o primeiro animal</button>{/if}{/if}
    </div>
  {:else}
    <div class="lista"><Tabela nome="Tutores" {vez}>
      {#snippet alto()}<th>Tutor</th><th>Telefone</th><th>Animais</th>{/snippet}
      {#snippet linhas()}
        {#each l ?? [] as x (x.id)}{@render linha(x)}{/each}
        {#if peloBicho.length}
          <tr class="dia"><td class="inteira" colspan="3">Pelo nome do animal</td></tr>
          {#each peloBicho as x (x.id)}{@render linha(x)}{/each}
        {/if}
      {/snippet}
    </Tabela></div>
    {#if cursor}<button class="bt" disabled={indo} onclick={() => busca(true)}>Mostrar mais</button>{/if}
  {/if}
</div>

{#if pop?.q === 'novo'}
  <Pop capa="paciente" titulo="Novo animal" sub="Quem já é tutor aqui aparece pelo nome ou telefone." de={pop.de} tipo="centro" largura={480} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<NovoAnimal onpronto={(p) => { fecha(); rota.vai(`/pacientes/${p.id}`); }} />{/snippet}
  </Pop>
{:else if pop?.q === 'tutor'}
  <Pop titulo={dele?.nome ?? pop.nome} sub={modo.q === 'muda' ? 'Mudou aqui, muda em todos os animais desta pessoa.' : modo.q === 'animal' ? 'Novo animal' : dele ? (dele.animais.length ? `Traz ${plural(dele.animais.length, 'animal', 'animais')}` : 'Nenhum animal ainda') : ''} de={pop.de} tipo="gaveta" largura={480} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      {#if modo.q !== 've'}
        <button class="bt solto volta" onclick={volta}>Voltar</button>
        {#if modo.q === 'muda'}<DoTutor t={modo.t} onpronto={volta} />
        {:else}<NovoAnimal tutor={modo.t} onpronto={(p) => { fecha(); rota.vai(`/pacientes/${p.id}`); }} />{/if}
      {:else}
        {#if erroDele}<p class="erro" role="alert">{erroDele} <button class="bt link" onclick={volta}>Tentar de novo</button></p>{/if}
        {#if !dele}{#if !erroDele}<Osso n={4} alto={48} />{/if}
        {:else}
          {const d = $derived(dele)}
          <section>
            <header class="linha larga"><h3>Contato</h3>{#if edita}<button class="bt solto" onclick={() => (modo = { q: 'muda', t: d })}>Mudar</button>{/if}</header>
            <dl>
              <div><dt>Telefone</dt><dd class={{ falta: !d.telefone }}>{d.telefone ? telefone(d.telefone) : 'Sem telefone. A confirmação não chega'}</dd></div>
              {#if d.email}<div><dt>E-mail</dt><dd>{d.email}</dd></div>{/if}
              {#if d.cpf}<div><dt>CPF</dt><dd>{d.cpf.replace(/^(\d{3})(\d{3})(\d{3})(\d{2})$/, '$1.$2.$3-$4')}</dd></div>{/if}
              <div><dt>Endereço</dt><dd class={{ vago: !d.endereco }}>{d.endereco ?? 'Não anotado'}</dd></div>
            </dl>
            {#if d.telefone}<div class="linha quebra"><a class="bt" href="tel:{d.telefone.replace(/[^\d+]/g, '')}">Ligar</a><a class="bt" href={zap(d.telefone.replace(/\D/g, ''), '')} target="_blank" rel="noreferrer">Abrir no WhatsApp</a></div>{/if}
          </section>
          <section>
            <h3>Animais</h3>
            <ul>{#each d.animais as a, i (a.id)}<li class="sobe" style:--i={i}><a href="/pacientes/{a.id}" {@attach liga} onclick={fecha}><b>{a.nome}</b><small>{especie(a.especie)}</small></a></li>{/each}</ul>
            {#if edita}<button class="bt" onclick={() => (modo = { q: 'animal', t: d })}>Novo animal deste tutor</button>{/if}
          </section>
        {/if}
      {/if}
    {/snippet}
  </Pop>
{/if}

<style>
  .nome {
    text-align: left;
  }
  .falta {
    color: var(--atencao);
  }
  .bichos {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .bicho {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    min-height: var(--alvo);
    padding: 0 10px;
    border: 1px solid var(--linha);
    border-radius: 6px;
    white-space: normal;
    overflow-wrap: anywhere;
    background: var(--papel);
    font-weight: 550;
    transition: border-color 140ms, background-color 140ms;
  }
  .bicho:hover {
    border-color: var(--tinta-3);
  }
  .bicho small {
    flex: none;
    color: var(--tinta-2);
    font-size: 12.5px;
    font-weight: 400;
  }
  .resto {
    border-color: transparent;
    background: none;
    color: var(--tinta-2);
    font-weight: 500;
  }
  /* Aqui quem precisa de lugar são os animais, não o nome da pessoa. */
  @media (min-width: 761px) {
    .lista td.um {
      width: 30%;
      min-width: 180px;
      max-width: 260px;
    }
    .lista td.inteira {
      width: 60%;
    }
  }
  @media (max-width: 760px) {
    .lista tr.toca td.inteira {
      padding: 7px 0 2px 12px;
    }
  }
  .vazia {
    display: grid;
    justify-items: start;
    gap: 6px;
    padding: 34px 28px;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  .vazia .bt {
    margin-top: 8px;
  }
  section + section {
    margin-top: 20px;
    padding-top: 16px;
    border-top: 1px solid var(--linha);
  }
  .volta {
    margin: -6px 0 8px -14px;
  }
  dl {
    margin: 4px 0 14px;
  }
  dl > div {
    display: grid;
    grid-template-columns: 92px minmax(0, 1fr);
    gap: 12px;
    padding: 6px 0;
  }
  dt {
    color: var(--tinta-2);
  }
  dd {
    overflow-wrap: anywhere;
  }
  .vago {
    color: var(--tinta-3);
  }
  ul {
    margin: 6px 0 12px;
  }
  li a {
    overflow-wrap: anywhere;
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-height: 44px;
    padding: 11px 0;
    border-bottom: 1px solid var(--linha);
  }
  li a:hover b {
    text-decoration: underline;
    text-decoration-color: var(--cor);
    text-decoration-thickness: 2px;
    text-underline-offset: 3px;
  }
  li b {
    font-weight: 600;
  }
  li small {
    flex: none;
    color: var(--tinta-2);
    font-size: 13px;
  }
</style>
