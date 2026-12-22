<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { ehErro, le, pede, quandoPerderSessao, recado } from '../nucleo/api';
  import { primeiro } from '../nucleo/texto';
  import type { Lista } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pop from '../pecas/Pop.svelte';
  import Recados from '../pecas/Recados.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';
  import Clinicas from './Clinicas.svelte';
  import type { Somas } from './dados';
  import Entra from './Entra.svelte';

  /** A casa da Silvea: outra porta, outra sessão e outro papel no banco. Aqui nada fala com as telas da clínica. */
  let eu = $state.raw<{ id: string; nome: string; email: string } | null>(null);
  let estado = $state<'abre' | 'entra' | 'dentro'>('abre');
  let erro = $state('');
  let casas = $state.raw<ClinicaDaPlataforma[]>([]);
  let cursor = $state<string | null>(null);
  let somas = $state.raw<Somas>({ implantacao: 0, ativa: 0, atencao: 0, suspensa: 0, encerrada: 0 });
  let planos = $state.raw<Plano[]>([]);
  let onde = $state(location.hash.slice(1) || 'clinicas');
  let pop = $state<Origem | null>(null);
  let eupop = $state<Origem | null>(null);
  const MENU = [{ v: 'clinicas', t: 'Clínicas', i: 'casa' }, { v: 'planos', t: 'Planos', i: 'carteira' }, { v: 'historico', t: 'Histórico', i: 'historia' }] as const;
  quandoPerderSessao(() => {
    if (estado === 'dentro') estado = 'entra';
  });
  type Pagina = Lista<ClinicaDaPlataforma> & { somas: Somas };
  async function carrega(mais = false): Promise<void> {
    const r = await le<Pagina>(`/plataforma/clinicas${mais && cursor ? `?cursor=${cursor}` : ''}`);
    casas = mais ? [...casas, ...r.itens] : r.itens;
    cursor = r.cursor ?? null;
    somas = r.somas;
  }
  async function abre(): Promise<void> {
    erro = '';
    try {
      eu = await le<NonNullable<typeof eu>>('/plataforma/eu', { publica: true });
      [planos] = await Promise.all([le<{ itens: Plano[] }>('/plataforma/planos').then((r) => r.itens), carrega()]);
      estado = 'dentro';
    } catch (e) {
      if (ehErro(e, 'sem_sessao')) estado = 'entra';
      else erro = recado(e);
    }
  }
  onMount(() => {
    void abre();
    const f = (): void => void (onde = location.hash.slice(1) || 'clinicas');
    addEventListener('hashchange', f);
    return () => removeEventListener('hashchange', f);
  });
  async function sai(): Promise<void> {
    await pede('POST', '/plataforma/sair').catch(() => {});
    location.reload();
  }
</script>

{#if erro}<main class="meio"><Vazio titulo="Não abriu" texto={erro} /><button class="bt tinta" onclick={abre}>Tentar de novo</button></main>
{:else if estado === 'entra'}<Entra onentrou={abre} />
{:else if estado === 'dentro' && eu}
  <div class="casca">
    <nav aria-label="Plataforma">
      <span class="marca"><Gota t={30} /><b>silvea</b></span>
      <div class="itens">{#each MENU as m (m.v)}<a href="#{m.v}" aria-current={onde === m.v ? 'page' : undefined}><Icone nome={m.i} />{m.t}</a>{/each}</div>
      <button class="promessa" onclick={(e) => (pop = origemDe(e))}><Icone nome="escudo" /><span><b>Sem dado de paciente</b><small>O que aparece aqui</small></span></button>
      <button class="eu" aria-label="{eu.nome}, sua conta" onclick={(e) => (eupop = origemDe(e))}><Rosto nome={eu.nome} t={36} /><span class="cresce corta">{eu.nome}</span></button>
    </nav>
    <main>
      {#key onde}
        {#if onde === 'planos'}{#await import('./Planos.svelte') then { default: Planos }}<Planos {planos} {casas} inteiro={!cursor} />{/await}
        {:else if onde === 'historico'}{#await import('./Historico.svelte') then { default: Historico }}<Historico {planos} />{/await}
        {:else}<Clinicas {casas} {somas} {planos} mais={cursor ? () => carrega(true) : null} onmudou={(c) => { casas = casas.some((x) => x.id === c.id) ? casas.map((x) => (x.id === c.id ? c : x)) : [...casas, c]; void carrega().catch(() => {}); }} onvelha={() => void carrega().catch(() => {})} />{/if}
      {/key}
    </main>
  </div>
{:else}<main class="meio"><Gota t={44} /></main>{/if}
{#if pop}<Pop titulo="O que a Silvea vê" de={pop} largura={400} onfecha={() => (pop = null)}>{#snippet children()}<ul class="ve"><li><Icone nome="certo" t={18} />Nome, endereço, plano e situação da clínica</li><li><Icone nome="certo" t={18} />Quantas pessoas usam e quando usaram</li><li><Icone nome="certo" t={18} />Quais módulos estão ligados</li><li class="nao"><Icone nome="cadeado" t={18} />Paciente, prontuário, agenda e dinheiro da clínica não chegam aqui. O banco recusa, mesmo se alguém tentar.</li></ul>{/snippet}</Pop>{/if}
{#if eupop && eu}<Pop titulo={eu.nome} sub={eu.email} de={eupop} largura={320} onfecha={() => (eupop = null)}>{#snippet children()}<button class="bt todo" data-foco onclick={sai}><Icone nome="sair" t={18} />{primeiro(eu!.nome)} vai sair</button>{/snippet}</Pop>{/if}
<Recados />

<style>
  .meio {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 16px;
    min-height: 100dvh;
  }
  .casca {
    display: grid;
    grid-template-columns: 232px minmax(0, 1fr);
    min-height: 100dvh;
  }
  nav {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    height: 100dvh;
    padding: 22px 16px 16px;
    border-right: 1px solid var(--linha);
  }
  .marca {
    display: flex;
    align-items: center;
    gap: 9px;
    margin: 0 8px 20px;
    font-size: 19px;
    letter-spacing: -0.04em;
  }
  .itens {
    display: grid;
    gap: 2px;
  }
  a {
    display: flex;
    align-items: center;
    gap: 13px;
    min-height: var(--alvo);
    padding: 0 14px;
    border-radius: var(--r);
    color: inherit;
    font-weight: 500;
    text-decoration: none;
  }
  a:hover {
    background: var(--nevoa);
  }
  [aria-current] {
    background: var(--nevoa);
    font-weight: 600;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    font-size: 12.5px;
    color: var(--tinta-2);
  }
  .promessa,
  .eu {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 8px 12px;
    border-radius: var(--r);
    text-align: left;
  }
  .promessa {
    margin-top: auto;
    background: var(--nevoa);
    font-size: 13px;
  }
  .eu:hover {
    background: var(--nevoa);
  }
  main:not(.meio) {
    width: 100%;
    max-width: 1240px;
    padding: 34px 40px 60px;
  }
  .ve {
    display: grid;
    gap: 12px;
  }
  .ve li {
    display: flex;
    gap: 12px;
  }
  .ve li :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--feito);
  }
  .ve .nao {
    padding: 14px;
    border-radius: var(--r);
    background: var(--nevoa);
  }
  .ve .nao :global(svg) {
    color: var(--tinta);
  }
  @media (max-width: 860px) {
    .casca {
      display: block;
    }
    nav {
      z-index: 5;
      flex-direction: row;
      align-items: center;
      height: auto;
      padding: 8px 12px;
      border: 0;
      border-bottom: 1px solid var(--linha);
      background: #fff;
    }
    .marca {
      margin: 0 auto 0 4px;
    }
    .marca b,
    .promessa,
    .eu span {
      display: none;
    }
    .itens {
      display: flex;
    }
    a {
      min-height: var(--alvo);
      padding: 0 12px;
    }
    a :global(svg) {
      display: none;
    }
    .eu {
      padding: 4px;
    }
    main:not(.meio) {
      padding: 24px 16px 60px;
    }
  }
</style>
