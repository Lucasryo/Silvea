<script lang="ts">
  import { soude } from './posso.svelte';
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
  import { PAPEIS, type Eu } from './papel';

  /** A casa da equipe Silvea: outra porta, outra sessão e outro papel no banco. Aqui nada fala com as telas da clínica. */
  let eu = $state.raw<Eu | null>(null);
  let estado = $state<'abre' | 'entra' | 'dentro'>('abre');
  let erro = $state('');
  let casas = $state.raw<ClinicaDaPlataforma[]>([]);
  let planos = $state.raw<Plano[]>([]);
  let onde = $state(location.hash.slice(1) || 'visao');
  let pop = $state.raw<{ q: 've' | 'eu' | 'menu'; de: Origem } | null>(null);
  /** Quatro perguntas: como está, quem são os clientes, o que quebrou e quem fez o quê. */
  const GRUPOS = [
    { g: '', l: [{ v: 'visao', t: 'Visão geral' }] },
    { g: 'Clientes', l: [{ v: 'clinicas', t: 'Clínicas' }, { v: 'recursos', t: 'Recursos' }, { v: 'cobranca', t: 'Cobrança' }, { v: 'uso', t: 'Uso' }] },
    { g: 'Operação', l: [{ v: 'sistema', t: 'Sistema' }, { v: 'erros', t: 'Erros' }, { v: 'registros', t: 'Registros' }, { v: 'alertas', t: 'Alertas' }] },
    { g: 'Segurança', l: [{ v: 'auditoria', t: 'Auditoria' }, { v: 'seguranca', t: 'Acessos' }, { v: 'chaves', t: 'Chaves' }, { v: 'equipe', t: 'Equipe' }] },
  ];
  const MENU = GRUPOS.flatMap((g) => g.l);
  /** No celular ficam as quatro de quem está de plantão; o resto abre em Mais. */
  const PLANTAO = ['visao', 'clinicas', 'erros', 'alertas'];
  /** Endereço antigo continua abrindo o lugar certo. */
  const ANTIGO: Record<string, string> = { planos: 'cobranca', historico: 'auditoria' };
  const parte = $derived(onde.split('/')[0] ?? '');
  const qual = $derived(onde.includes('/') ? onde.slice(onde.indexOf('/') + 1) : null);
  const aqui = $derived(MENU.find((m) => m.v === (ANTIGO[parte] ?? parte)) ?? MENU[0]!);
  let contas = $state.raw<{ erros: number; alertas: number; mal: boolean }>({ erros: 0, alertas: 0, mal: false });
  let busca = $state.raw<{ de?: Origem } | null>(null);
  const pedem = $derived(casas.reduce((t, c) => t + c.pedidos.length, 0));
  const vai = (h: string): void => void (location.hash = h);
  /** Quanto espera em cada tela, no próprio menu. Falhou, fica o número de antes. */
  const olhaContas = (): Promise<void> => le<{ incidentes: { nivel: string }[]; erros: { abertos: number } }>('/plataforma/resumo').then((r) => void (contas = { erros: r.erros.abertos, alertas: r.incidentes.length, mal: r.incidentes.some((i) => i.nivel === 'mal') }), () => {});
  const nDe = (v: string): number => (v === 'recursos' ? pedem : v === 'erros' ? contas.erros : v === 'alertas' ? contas.alertas : 0);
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
      soude(eu.papel);
      [planos] = await Promise.all([le<{ itens: Plano[] }>('/plataforma/planos').then((r) => r.itens), carrega()]);
      estado = 'dentro';
      void olhaContas();
    } catch (e) {
      if (ehErro(e, 'sem_sessao')) estado = 'entra';
      else erro = recado(e);
    }
  }
  onMount(() => {
    void abre();
    const f = (): void => void ((onde = location.hash.slice(1) || 'visao'), estado === 'dentro' && void olhaContas());
    const k = (e: KeyboardEvent): void => {
      if (estado !== 'dentro' || e.key.toLowerCase() !== 'k' || !(e.ctrlKey || e.metaKey)) return;
      e.preventDefault();
      busca ??= {};
    };
    const t = setInterval(() => void (document.hidden || estado !== 'dentro' || olhaContas()), 60_000);
    addEventListener('hashchange', f);
    addEventListener('keydown', k);
    return () => {
      clearInterval(t);
      removeEventListener('hashchange', f);
      removeEventListener('keydown', k);
    };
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
      {#snippet item(m: { v: string; t: string }, f?: () => void)}<a href="#{m.v}" class={{ plantao: PLANTAO.includes(m.v) }} aria-current={aqui.v === m.v ? 'page' : undefined} onclick={f}><span>{m.t}</span>{#if nDe(m.v)}<b class={['n', { mal: m.v === 'alertas' && contas.mal, quieto: m.v === 'erros' }]} aria-label="{nDe(m.v)} esperando">{nDe(m.v)}</b>{/if}</a>{/snippet}
      <button class="achar" onclick={(e) => (busca = { de: origemDe(e) })}><span class="cresce">Procurar</span><kbd>Ctrl K</kbd></button>
      <div class="itens">{#each GRUPOS as g (g.g)}{#if g.g}<p class="grupo">{g.g}</p>{/if}{#each g.l as m (m.v)}{@render item(m)}{/each}{/each}<button class="mais" aria-current={PLANTAO.includes(aqui.v) ? undefined : 'page'} onclick={(e) => (pop = { q: 'menu', de: origemDe(e) })}>{PLANTAO.includes(aqui.v) ? 'Mais' : aqui.t}</button></div>
      <button class="eu" aria-label="{eu.nome}, sua conta" onclick={(e) => (pop = { q: 'eu', de: origemDe(e) })}><Rosto nome={eu.nome} t={32} /><span class="cresce"><b class="corta">{eu.nome}</b><small class="corta">{PAPEIS[eu.papel].t}</small></span></button>
    </nav>
    <header><h1>{aqui.t}</h1><button class="bt solto ve-topo" onclick={(e) => (pop = { q: 've', de: origemDe(e) })}>Sem dado de paciente</button><button class="bt solto achar-topo" onclick={(e) => (busca = { de: origemDe(e) })}>Procurar</button><button class="bt so conta" aria-label="Sua conta" onclick={(e) => (pop = { q: 'eu', de: origemDe(e) })}><Rosto nome={eu.nome} t={26} /></button></header>
    <main>
      {#key aqui.v}
        {#if aqui.v === 'visao'}{#await import('./Visao.svelte') then { default: Visao }}<Visao {planos} />{/await}
        {:else if aqui.v === 'recursos'}{#await import('./Recursos.svelte') then { default: Recursos }}<Recursos abre={qual} onmexeu={recarrega} />{/await}
        {:else if aqui.v === 'cobranca'}{#await import('./Cobranca.svelte') then { default: Cobranca }}<Cobranca aba={parte === 'planos' ? 'planos' : 'mes'} {planos} {casas} onplano={(p) => { planos = planos.some((x) => x.id === p.id) ? planos.map((x) => (x.id === p.id ? p : x)) : [...planos, p]; recarrega(); }} onclinica={(id) => vai(`clinicas/${id}`)} />{/await}
        {:else if aqui.v === 'uso'}{#await import('./Uso.svelte') then { default: Uso }}<Uso {qual} />{/await}
        {:else if aqui.v === 'sistema'}{#await import('./Sistema.svelte') then { default: Sistema }}<Sistema aba={qual === 'rotas' || qual === 'disponibilidade' || qual === 'maquina' ? qual : 'agora'} {planos} onclinica={(id) => vai(`clinicas/${id}`)} />{/await}
        {:else if aqui.v === 'erros'}{#await import('./Erros.svelte') then { default: Erros }}<Erros {qual} eu={eu!} {planos} />{/await}
        {:else if aqui.v === 'registros'}{#await import('./Registros.svelte') then { default: Registros }}<Registros {qual} />{/await}
        {:else if aqui.v === 'alertas'}{#await import('./Alertas.svelte') then { default: Alertas }}<Alertas aba={qual === 'regras' || qual === 'canais' ? qual : 'incidentes'} qual={qual === 'regras' || qual === 'canais' ? null : qual} eu={eu!} onmudou={olhaContas} />{/await}
        {:else if aqui.v === 'auditoria'}{#await import('./Auditoria.svelte') then { default: Auditoria }}<Auditoria {planos} {qual} />{/await}
        {:else if aqui.v === 'seguranca'}{#await import('./Seguranca.svelte') then { default: Seguranca }}<Seguranca eu={eu!} />{/await}
        {:else if aqui.v === 'chaves'}{#await import('./Chaves.svelte') then { default: Chaves }}<Chaves manda={eu!.papel === 'dono'} />{/await}
        {:else if aqui.v === 'equipe'}{#await import('./Equipe.svelte') then { default: Equipe }}<Equipe eu={eu!} />{/await}
        {:else}{#await import('./Clinicas.svelte') then { default: Clinicas }}<Clinicas {casas} {planos} abre={qual} onmudou={mudou} onvelha={recarrega} />{/await}{/if}
      {/key}
    </main>
  </div>
{:else}<main class="meio"><Gota t={44} /></main>{/if}
{#if pop?.q === 've'}<Pop titulo="O que a Silvea vê" de={pop.de} largura={400} onfecha={() => (pop = null)}>{#snippet children()}<ul class="ve"><li>Nome, endereço, plano e situação da clínica</li><li>Quantas pessoas usam e quando usaram</li><li>Quais recursos estão ligados, o que ela paga e se já pagou</li><li>O que falhou, em que caminho, em que clínica e em que aparelho. Nunca quem pediu, nem o que escreveu</li><li class="nao">Paciente, prontuário, agenda e dinheiro da clínica não chegam aqui. O banco recusa, mesmo se alguém tentar.</li></ul>{/snippet}</Pop>
{:else if pop?.q === 'menu'}<Pop titulo="Painel" de={pop.de} tipo="centro" largura={400} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="tudo">{#each GRUPOS as g (g.g)}<div>{#if g.g}<p class="grupo">{g.g}</p>{/if}{#each g.l as m (m.v)}<a href="#{m.v}" aria-current={aqui.v === m.v ? 'page' : undefined} onclick={fecha}><span>{m.t}</span>{#if nDe(m.v)}<b class="n">{nDe(m.v)}</b>{/if}</a>{/each}</div>{/each}</div>{/snippet}</Pop>
{:else if pop && eu}<Pop titulo={eu.nome} sub="{eu.email}. {PAPEIS[eu.papel].t}: {PAPEIS[eu.papel].faz.toLowerCase()}" de={pop.de} largura={320} onfecha={() => (pop = null)}>{#snippet children()}<button class="bt todo" data-foco onclick={sai}>Sair da plataforma</button>{/snippet}</Pop>{/if}
{#if busca}{#await import('./Busca.svelte') then { default: Busca }}<Busca telas={MENU} {casas} de={busca?.de} onfecha={() => (busca = null)} />{/await}{/if}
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
    margin: 12px 12px 10px;
    padding: 0 11px;
    border-radius: var(--r);
    background: var(--tinta);
    color: #fff;
    font-size: 13.5px;
    font-weight: 600;
  }
  .itens {
    flex: 1;
    min-height: 0;
    padding: 0 12px 12px;
    overflow-y: auto;
  }
  .grupo {
    padding: 14px 11px 4px;
    color: var(--tinta-3);
    font-size: 12px;
    font-weight: 500;
  }
  .achar {
    display: flex;
    align-items: center;
    min-height: 34px;
    margin: 0 12px 10px;
    padding: 0 8px 0 11px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r);
    color: var(--tinta-2);
    font-size: 13.5px;
    text-align: left;
  }
  .achar:hover {
    background: var(--nevoa);
  }
  kbd {
    font: inherit;
    color: var(--tinta-3);
    font-size: 12px;
  }
  .mais,
  .achar-topo {
    display: none;
  }
  .tudo {
    display: grid;
    margin: -8px -8px 0;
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
  .n.quieto {
    background: var(--bandeja, #f5f5f4);
    color: var(--tinta-2);
  }
  .n.mal {
    background: var(--critico);
    color: #fff;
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
    .eu,
    .achar,
    .itens .grupo,
    .itens a:not(.plantao) {
      display: none;
    }
    .conta,
    .ve-topo {
      display: none;
    }
    .achar-topo {
      display: inline-flex;
    }
    .itens {
      display: flex;
      padding: 0;
      overflow: visible;
    }
    .mais {
      display: block;
      flex: 1;
      color: var(--tinta-2);
      font-size: 11px;
      font-weight: 500;
      text-align: center;
    }
    .mais[aria-current] {
      color: var(--tinta);
      font-weight: 600;
      box-shadow: inset 0 2px var(--ambar);
    }
    .itens a {
      flex: 1;
      flex-direction: column;
      justify-content: center;
      gap: 3px;
      min-height: 58px;
      font-size: 11px;
    }
    .itens .n {
      position: absolute;
      top: 6px;
      right: calc(50% - 30px);
      min-width: 17px;
      height: 17px;
      padding: 0 4px;
      font-size: 11px;
    }
    .itens a[aria-current]::before {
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
