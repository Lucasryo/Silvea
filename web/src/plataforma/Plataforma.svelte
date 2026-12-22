<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { ehErro, le, pede, quandoPerderSessao, recado } from '../nucleo/api';
  import type { Lista } from '../nucleo/tipos';
  import Gota from '../pecas/Gota.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Logo from '../pecas/Logo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Recados from '../pecas/Recados.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Vazio from '../pecas/Vazio.svelte';

  /** A casa da equipe Silvea: outra porta, outra sessão e outro papel no banco. Aqui nada fala com as telas da clínica. */
  let eu = $state.raw<{ id: string; nome: string; email: string } | null>(null);
  let estado = $state<'abre' | 'entra' | 'dentro'>('abre');
  let erro = $state('');
  let casas = $state.raw<ClinicaDaPlataforma[]>([]);
  let planos = $state.raw<Plano[]>([]);
  let onde = $state(location.hash.slice(1) || 'clinicas');
  let pop = $state.raw<{ q: 've' | 'eu'; de: Origem } | null>(null);
  /** `#sistema`, ou `#recursos/estoque` para já abrir um. Planos e histórico são abas, com endereço próprio. */
  const MENU = [{ v: 'clinicas', t: 'Clínicas' }, { v: 'recursos', t: 'Recursos' }, { v: 'cobranca', t: 'Cobrança', tem: 'planos' }, { v: 'sistema', t: 'Sistema' }, { v: 'equipe', t: 'Equipe', tem: 'historico' }] as const;
  const [parte = '', qual = null] = $derived(onde.split('/'));
  const aqui = $derived(MENU.find((m) => m.v === parte || ('tem' in m && m.tem === parte)) ?? MENU[0]);
  const pedem = $derived(casas.reduce((t, c) => t + c.pedidos.length, 0));
  const vai = (h: string): void => void (location.hash = h);
  const recarrega = (): void => void carrega().catch(() => {});
  quandoPerderSessao(() => {
    if (estado === 'dentro') estado = 'entra';
  });
  /** Todas as páginas: a tabela ordena por saúde e soma os planos, e metade da lista daria conta errada. */
  async function carrega(): Promise<void> {
    const todas: ClinicaDaPlataforma[] = [];
    let cursor: string | null = null;
    do {
      const r: Lista<ClinicaDaPlataforma> = await le(`/plataforma/clinicas${cursor ? `?cursor=${cursor}` : ''}`);
      todas.push(...r.itens);
      cursor = r.cursor ?? null;
    } while (cursor);
    casas = todas;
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
  function mudou(c: ClinicaDaPlataforma): void {
    casas = casas.some((x) => x.id === c.id) ? casas.map((x) => (x.id === c.id ? c : x)) : [...casas, c];
  }
</script>

{#if erro}<main class="meio"><Vazio titulo="Não abriu" texto={erro}><button class="bt tinta" onclick={abre}>Tentar de novo</button></Vazio></main>
{:else if estado === 'entra'}{#await import('./Entra.svelte') then { default: Entra }}<Entra onentrou={abre} />{/await}
{:else if estado === 'dentro' && eu}
  <div class="casca">
    <nav aria-label="Menu">
      <span class="marca"><Logo t={22} /></span>
      <p class="casa">Equipe Silvea</p>
      <div class="itens">{#each MENU as m (m.v)}<a href="#{m.v}" aria-current={aqui.v === m.v ? 'page' : undefined}><span>{m.t}</span>{#if m.v === 'recursos' && pedem}<b class="n" aria-label="{pedem} sem resposta">{pedem}</b>{/if}</a>{/each}</div>
      <button class="eu" aria-label="{eu.nome}, sua conta" onclick={(e) => (pop = { q: 'eu', de: origemDe(e) })}><Rosto nome={eu.nome} t={32} /><span class="cresce"><b class="corta">{eu.nome}</b><small class="corta">{eu.email}</small></span></button>
    </nav>
    <header><h1>{aqui.t}</h1><button class="bt solto" onclick={(e) => (pop = { q: 've', de: origemDe(e) })}>Sem dado de paciente</button><button class="bt so conta" aria-label="Sua conta" onclick={(e) => (pop = { q: 'eu', de: origemDe(e) })}><Rosto nome={eu.nome} t={26} /></button></header>
    <main>
      {#key aqui.v}
        {#if aqui.v === 'recursos'}{#await import('./Recursos.svelte') then { default: Recursos }}<Recursos abre={qual} onmexeu={recarrega} />{/await}
        {:else if aqui.v === 'cobranca'}{#await import('./Cobranca.svelte') then { default: Cobranca }}<Cobranca aba={parte === 'planos' ? 'planos' : 'mes'} {planos} {casas} onplano={(p) => { planos = planos.some((x) => x.id === p.id) ? planos.map((x) => (x.id === p.id ? p : x)) : [...planos, p]; recarrega(); }} onclinica={(id) => vai(`clinicas/${id}`)} />{/await}
        {:else if aqui.v === 'sistema'}{#await import('./Sistema.svelte') then { default: Sistema }}<Sistema {planos} onrecurso={(id) => vai(`recursos/${id}`)} onclinica={(id) => vai(`clinicas/${id}`)} />{/await}
        {:else if aqui.v === 'equipe'}{#await import('./Equipe.svelte') then { default: Equipe }}<Equipe aba={parte === 'historico' ? 'historico' : 'gente'} eu={eu!.id} {planos} />{/await}
        {:else}{#await import('./Clinicas.svelte') then { default: Clinicas }}<Clinicas {casas} {planos} abre={qual} onmudou={mudou} onvelha={recarrega} />{/await}{/if}
      {/key}
    </main>
  </div>
{:else}<main class="meio"><Gota t={44} /></main>{/if}
{#if pop?.q === 've'}<Pop titulo="O que a Silvea vê" de={pop.de} largura={400} onfecha={() => (pop = null)}>{#snippet children()}<ul class="ve"><li>Nome, endereço, plano e situação da clínica</li><li>Quantas pessoas usam e quando usaram</li><li>Quais recursos estão ligados, o que ela paga e se já pagou</li><li>Quantos pedidos o sistema atendeu e quantos falharam</li><li class="nao">Paciente, prontuário, agenda e dinheiro da clínica não chegam aqui. O banco recusa, mesmo se alguém tentar.</li></ul>{/snippet}</Pop>
{:else if pop && eu}<Pop titulo={eu.nome} sub={eu.email} de={pop.de} largura={320} onfecha={() => (pop = null)}>{#snippet children()}<button class="bt todo" data-foco onclick={sai}>Sair da plataforma</button>{/snippet}</Pop>{/if}
<Recados />

<style>
  .meio {
    display: grid;
    place-content: center;
    justify-items: center;
    min-height: 100dvh;
  }
  .casca {
    display: grid;
    grid-template: 60px minmax(0, 1fr) / 224px minmax(0, 1fr);
    min-height: 100dvh;
  }
  nav {
    grid-row: 1 / 3;
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    height: 100dvh;
    border-right: 1px solid var(--linha);
  }
  .marca {
    display: flex;
    align-items: center;
    height: 60px;
    padding: 0 20px;
    border-bottom: 1px solid var(--linha);
  }
  .casa {
    display: flex;
    align-items: center;
    gap: 9px;
    min-height: 38px;
    margin: 12px 12px 14px;
    padding: 0 11px;
    border-radius: var(--r);
    background: var(--tinta);
    color: #fff;
    font-size: 13.5px;
    font-weight: 600;
  }
  .itens {
    flex: 1;
    padding: 0 12px;
  }
  a {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: var(--alvo);
    padding: 0 11px;
    border-radius: var(--r);
    color: var(--tinta-2);
    font-size: 13.5px;
    font-weight: 500;
  }
  a:hover {
    background: var(--nevoa);
    color: var(--tinta);
  }
  a[aria-current] {
    color: var(--tinta);
    font-weight: 600;
  }
  a[aria-current] :global(svg) {
    color: var(--tinta);
  }
  a[aria-current]::before {
    content: '';
    position: absolute;
    left: -12px;
    top: calc(50% - 8px);
    width: 3px;
    height: 16px;
    border-radius: 0 3px 3px 0;
    background: var(--ambar);
  }
  .n {
    display: grid;
    place-items: center;
    min-width: 20px;
    height: 20px;
    margin-left: auto;
    padding: 0 6px;
    border-radius: 6px;
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 12px;
  }
  .eu {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 58px;
    padding: 8px 18px;
    border-top: 1px solid var(--linha);
    font-size: 13px;
    text-align: left;
  }
  .eu:hover {
    background: var(--nevoa);
  }
  b,
  small {
    display: block;
  }
  b {
    font-weight: 600;
  }
  small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  header {
    position: sticky;
    top: 0;
    z-index: 6;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 24px;
    border-bottom: 1px solid var(--linha);
    background: #fff;
  }
  h1 {
    margin-right: auto;
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.014em;
  }
  .conta {
    display: none;
  }
  main {
    min-width: 0;
  }
  .ve {
    display: grid;
    gap: 10px;
  }
  .ve li {
    display: flex;
    gap: 10px;
  }
  .ve :global(svg) {
    flex: none;
    margin-top: 1px;
    color: var(--feito);
  }
  .ve .nao {
    padding-top: 12px;
    border-top: 1px solid var(--linha);
  }
  .ve .nao :global(svg) {
    color: var(--tinta-2);
  }
  @media (max-width: 900px) {
    .casca {
      grid-template: 54px minmax(0, 1fr) / minmax(0, 1fr);
      padding-bottom: calc(62px + env(safe-area-inset-bottom));
    }
    nav {
      position: fixed;
      inset: auto 0 0;
      z-index: 10;
      grid-row: auto;
      height: auto;
      padding-bottom: env(safe-area-inset-bottom);
      border: 0;
      border-top: 1px solid var(--linha);
      background: #fff;
    }
    .marca,
    .casa,
    .eu {
      display: none;
    }
    .conta {
      display: inline-flex;
    }
    .itens {
      display: flex;
      padding: 0;
    }
    a {
      flex: 1;
      flex-direction: column;
      justify-content: center;
      gap: 3px;
      min-height: 58px;
      font-size: 11px;
    }
    .n {
      position: absolute;
      top: 6px;
      right: calc(50% - 30px);
      min-width: 17px;
      height: 17px;
      padding: 0 4px;
      font-size: 11px;
    }
    a[aria-current]::before {
      left: calc(50% - 13px);
      top: 0;
      width: 26px;
      height: 2px;
    }
    header {
      padding: 0 12px 0 16px;
    }
  }
</style>
