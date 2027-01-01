<script lang="ts">
  import { onMount } from 'svelte';
  import type { ClinicaDaPlataforma, Plano } from '../gestao/tipos';
  import { le, pede } from '../nucleo/api';
  import { app } from '../nucleo/app.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Logo from '../pecas/Logo.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Recados from '../pecas/Recados.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import { ASSUNTOS, assuntoDe, INICIO, plantaoDe, telaDe, type Parte } from './menu';
  import { PAPEIS, pode, type Eu } from './papel';
  import { ouveVoltar } from './voltar';

  /** O menu, o cabeçalho e a tela da vez. Cinco assuntos; só o aberto mostra as telas dele, e os outros dizem quanto espera lá dentro. */
  interface Props { eu: Eu; casas: ClinicaDaPlataforma[]; planos: Plano[]; recarrega: () => void }
  let { eu, casas = $bindable(), planos = $bindable(), recarrega }: Props = $props();
  let onde = $state(location.hash.slice(1) || 'visao');
  let pop = $state.raw<{ q: 've' | 'eu' | 'menu'; de: Origem } | null>(null);
  let busca = $state.raw<{ de?: Origem } | null>(null);
  const parte = $derived(onde.split('/')[0] ?? '');
  const qual = $derived(onde.includes('/') ? onde.slice(onde.indexOf('/') + 1) : null);
  const aqui = $derived(telaDe(onde === 'site/planos' ? 'planos' : parte));
  const daqui = $derived(assuntoDe(aqui.v));
  const plantao = $derived(plantaoDe(eu.papel));
  const assuntos = $derived(ASSUNTOS.map((a) => ({ ...a, l: a.l.filter((x) => !x.so || pode(eu, x.so)) })));
  /** O assunto que a pessoa abriu para olhar. Mudou de tela, volta a valer o da tela. */
  let olhado = $state<string | null>(null);
  const aberto = $derived(olhado ?? daqui);
  let contas = $state.raw<{ erros: number; alertas: number; mal: boolean; chamados: number }>({ erros: 0, alertas: 0, mal: false, chamados: 0 });
  const pedem = $derived(casas.reduce((t, c) => t + c.pedidos.length, 0));
  const vai = (h: string): void => void (location.hash = h);
  interface Contas { incidentes: { nivel: string }[]; erros: { abertos: number } }
  /** Quanto espera em cada tela, no próprio menu. Falhou, fica o número de antes. */
  const olhaContas = (): Promise<void> => le<Contas>('/plataforma/resumo').then((r) => void (contas = { erros: r.erros.abertos, alertas: r.incidentes.length, mal: r.incidentes.some((i) => i.nivel === 'mal'), chamados: contas.chamados }), () => {}).then(() => le<{ somas?: { novo: number; andando: number } }>('/plataforma/chamados?situacao=novo&quem=ninguem')).then((r) => void (contas = { ...contas, chamados: (r.somas?.novo ?? 0) + (r.somas?.andando ?? 0) }), () => {});
  const nDe = (v: string): number => (v === 'recursos' ? pedem : v === 'erros' ? contas.erros : v === 'alertas' || (v === 'visao' && contas.mal) ? contas.alertas : v === 'chamados' ? contas.chamados : 0);
  /** Assunto fechado conta só o que pede uma pessoa. Erro anotado não pede: fica na linha dele. */
  const nDoAssunto = (l: Parte[]): number => l.reduce((t, x) => t + (x.v === 'erros' ? 0 : nDe(x.v)), 0);
  onMount(() => {
    void olhaContas();
    const vale = ouveVoltar();
    const f = (): void => void (vale() && ((onde = location.hash.slice(1) || 'visao'), (olhado = null), void olhaContas()));
    const k = (e: KeyboardEvent): void => {
      if (e.key.toLowerCase() !== 'k' || !(e.ctrlKey || e.metaKey)) return;
      e.preventDefault();
      busca ??= {};
    };
    const t = setInterval(() => void (document.hidden || olhaContas()), 60_000);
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
  function mudouPlano(p: Plano): void {
    planos = planos.some((x) => x.id === p.id) ? planos.map((x) => (x.id === p.id ? p : x)) : [...planos, p];
    recarrega();
  }
  const naClinica = (id: string): void => vai(`clinicas/${id}`);
</script>

{#snippet conta(v: string, n: number)}{#if n}<b class={['n', { mal: (v === 'alertas' || v === 'visao' || v === 'casa') && contas.mal, quieto: v === 'erros' }]} aria-label="{n} esperando">{n}</b>{/if}{/snippet}
{#snippet item(m: Parte, f?: () => void)}<a href="#{m.v}" class={{ plantao: plantao.includes(m.v) }} aria-current={aqui.v === m.v ? 'page' : undefined} onclick={f}><span>{m.t}</span>{@render conta(m.v, nDe(m.v))}</a>{/snippet}
<div class="casca">
  <nav aria-label="Menu">
    <span class="marca"><Logo t={22} /></span>
    <p class="casa">Equipe Silvea</p>
    <button class="achar" onclick={(e) => (busca = { de: origemDe(e) })}><span class="cresce">Procurar ou fazer</span><kbd>Ctrl K</kbd></button>
    <div class="itens">
      {@render item(INICIO)}
      {#each assuntos as a (a.g)}
        <button class={['assunto', { daqui: a.g === daqui }]} aria-expanded={aberto === a.g} onclick={() => (olhado = aberto === a.g ? (a.g === daqui ? '' : null) : a.g)}><span class="cresce">{a.t}</span>{#if aberto !== a.g}{@render conta(a.g, nDoAssunto(a.l))}{/if}</button>
        {#if aberto === a.g}<div class="dentro surge">{#each a.l as m (m.v)}{@render item(m)}{/each}</div>{/if}
      {/each}
    </div>
    <div class="embaixo">{#each plantao as v (v)}{@render item(telaDe(v))}{/each}<button class="mais" aria-current={plantao.includes(aqui.v) ? undefined : 'page'} onclick={(e) => (pop = { q: 'menu', de: origemDe(e) })}>Mais</button></div>
    <button class="eu" aria-label="{eu.nome}, sua conta" onclick={(e) => (pop = { q: 'eu', de: origemDe(e) })}><Rosto nome={eu.nome} t={32} /><span class="cresce"><b class="corta">{eu.nome}</b><small class="corta">{PAPEIS[eu.papel].t}</small></span></button>
  </nav>
  <header><h1>{aqui.t}</h1><button class="bt solto ve-topo" onclick={(e) => (pop = { q: 've', de: origemDe(e) })}>Sem dado de paciente</button><button class="bt solto achar-topo" onclick={(e) => (busca = { de: origemDe(e) })}>Procurar</button><button class="bt so conta" aria-label="Sua conta" onclick={(e) => (pop = { q: 'eu', de: origemDe(e) })}><Rosto nome={eu.nome} t={26} /></button></header>
  <main>
    {#if app.nova}<p class="recado surge" role="status"><span class="cresce">Há uma versão nova do painel. Atualize quando terminar o que está fazendo.</span><button class="bt solto" onclick={() => location.reload()}>Atualizar</button></p>{/if}
    {#key aqui.v}
      {#if aqui.v === 'visao'}{#await import('./Visao.svelte') then { default: Visao }}<Visao {planos} />{/await}
      {:else if aqui.v === 'receita'}{#await import('./Receita.svelte') then { default: Receita }}<Receita aba={qual === 'fica' || qual === 'adiante' ? qual : 'mes'} onclinica={naClinica} />{/await}
      {:else if aqui.v === 'gastos'}{#await import('./Gastos.svelte') then { default: Gastos }}<Gastos novo={qual === 'novo'} />{/await}
      {:else if aqui.v === 'cobranca'}{#await import('./Cobranca.svelte') then { default: Cobranca }}<Cobranca aba={parte === 'assinaturas' || parte === 'notas' ? parte : 'mes'} atrasadas={qual === 'atrasadas'} {planos} {casas} onplano={mudouPlano} onplanos={(l) => (planos = l)} onclinica={naClinica} />{/await}
      {:else if aqui.v === 'planos'}{#await import('./Cobranca.svelte') then { default: Cobranca }}<Cobranca aba={parte === 'cupons' ? parte : 'planos'} novo={parte === 'cupons' && qual === 'novo'} {planos} {casas} onplano={mudouPlano} onplanos={(l) => (planos = l)} onclinica={naClinica} />{/await}
      {:else if aqui.v === 'venda'}{#await import('./Venda.svelte') then { default: Venda }}<Venda />{/await}
      {:else if aqui.v === 'provedores'}{#await import('./Provedores.svelte') then { default: Provedores }}<div class="pagina-p"><Provedores /></div>{/await}
      {:else if aqui.v === 'abertura'}{#await Promise.all([import('./AvisoVenda.svelte'), import('./Abertura.svelte')]) then [{ default: AvisoVenda }, { default: Abertura }]}<AvisoVenda /><Abertura {planos} novo={qual === 'novo'} dono={eu.papel === 'dono'} onclinica={naClinica} onmudou={recarrega} />{/await}
      {:else if aqui.v === 'site'}{#await import('./Site.svelte') then { default: Site }}<Site aba={qual === 'dados' ? 'dados' : 'promocoes'} {planos} dono={eu.papel === 'dono'} />{/await}
      {:else if aqui.v === 'implantacao'}{#await import('./Implantacao.svelte') then { default: Implantacao }}<Implantacao onclinica={naClinica} />{/await}
      {:else if aqui.v === 'chamados'}{#await import('./Chamados.svelte') then { default: Chamados }}<Chamados {qual} {casas} {eu} onclinica={naClinica} onmudou={olhaContas} />{/await}
      {:else if aqui.v === 'saude'}{#if parte === 'uso'}{#await import('./Uso.svelte') then { default: Uso }}<Uso {qual} />{/await}{:else}{#await import('./SaudeDasClinicas.svelte') then { default: SaudeDasClinicas }}<SaudeDasClinicas onclinica={naClinica} />{/await}{/if}
      {:else if aqui.v === 'limites'}{#await import('./Limites.svelte') then { default: Limites }}<Limites aba={qual === 'planos' ? 'planos' : 'perto'} {planos} onplano={mudouPlano} onclinica={(id) => vai(`clinicas/${id}/limites`)} />{/await}
      {:else if aqui.v === 'tarefas'}{#await import('./Tarefas.svelte') then { default: Tarefas }}<Tarefas nova={qual === 'nova'} {casas} {eu} onclinica={naClinica} />{/await}
      {:else if aqui.v === 'recursos'}{#await import('./Recursos.svelte') then { default: Recursos }}<Recursos abre={qual === 'pedidos' ? null : qual} pedidos={qual === 'pedidos'} onmexeu={recarrega} />{/await}
      {:else if aqui.v === 'estrutura'}{#await import('./Estrutura.svelte') then { default: Estrutura }}<Estrutura />{/await}
      {:else if aqui.v === 'sistema'}{#await import('./Sistema.svelte') then { default: Sistema }}<Sistema aba={qual === 'rotas' || qual === 'disponibilidade' || qual === 'maquina' ? qual : 'agora'} {planos} onclinica={naClinica} />{/await}
      {:else if aqui.v === 'erros'}{#await import('./Erros.svelte') then { default: Erros }}<Erros {qual} {eu} {planos} />{/await}
      {:else if aqui.v === 'registros'}{#await import('./Registros.svelte') then { default: Registros }}<Registros {qual} />{/await}
      {:else if aqui.v === 'alertas'}{#await import('./Alertas.svelte') then { default: Alertas }}<Alertas aba={qual === 'regras' || qual === 'canais' ? qual : 'incidentes'} qual={qual === 'regras' || qual === 'canais' ? null : qual} {eu} onmudou={olhaContas} />{/await}
      {:else if aqui.v === 'programa'}{#await import('./Programa.svelte') then { default: Programa }}<Programa />{/await}
      {:else if aqui.v === 'api'}{#await import('./ApiAberta.svelte') then { default: ApiAberta }}<ApiAberta aba={parte === 'entregas' ? 'entregas' : 'api'} {qual} onclinica={naClinica} />{/await}
      {:else if aqui.v === 'ligacoes'}{#await import('./Ligacoes.svelte') then { default: Ligacoes }}<Ligacoes onclinica={naClinica} />{/await}
      {:else if aqui.v === 'auditoria'}{#await import('./Auditoria.svelte') then { default: Auditoria }}<Auditoria {planos} {qual} />{/await}
      {:else if aqui.v === 'seguranca'}{#await import('./Seguranca.svelte') then { default: Seguranca }}<Seguranca {eu} />{/await}
      {:else if aqui.v === 'chaves'}{#await import('./Chaves.svelte') then { default: Chaves }}<Chaves manda={eu.papel === 'dono'} />{/await}
      {:else if aqui.v === 'equipe'}{#await import('./Equipe.svelte') then { default: Equipe }}<Equipe {eu} />{/await}
      {:else}{#await import('./Clinicas.svelte') then { default: Clinicas }}<Clinicas {casas} {planos} abre={qual} onmudou={mudou} onvelha={recarrega} />{/await}{/if}
    {/key}
  </main>
</div>
{#if pop?.q === 've'}<Pop capa="regra" titulo="O que a Silvea vê" de={pop.de} largura={400} onfecha={() => (pop = null)}>{#snippet children()}<ul class="ve"><li>Nome, endereço, plano e situação da clínica</li><li>Quantas pessoas usam e quando usaram</li><li>Quais recursos e ligações estão ligados, o que ela paga e se já pagou</li><li>O que falhou, em que caminho, em que clínica e em que aparelho. Nunca quem pediu, nem o que escreveu</li><li>O chamado que alguém da clínica escreveu para nós</li><li class="nao">Paciente, prontuário, agenda e dinheiro da clínica não chegam aqui. O banco recusa, mesmo se alguém tentar.</li></ul>{/snippet}</Pop>
{:else if pop?.q === 'menu'}<Pop titulo="Painel" de={pop.de} tipo="centro" largura={400} onfecha={() => (pop = null)}>{#snippet children(fecha)}<div class="tudo"><div>{@render item(INICIO, fecha)}</div>{#each assuntos as a (a.g)}<div><p class="grupo">{a.t}</p><div class="dois">{#each a.l as m (m.v)}{@render item(m, fecha)}{/each}</div></div>{/each}</div>{/snippet}</Pop>
{:else if pop}<Pop titulo={eu.nome} sub="{eu.email}. {PAPEIS[eu.papel].t}: {PAPEIS[eu.papel].faz.toLowerCase()}" de={pop.de} largura={320} onfecha={() => (pop = null)}>{#snippet children()}<button class="bt todo" data-foco onclick={sai}>Sair da plataforma</button>{/snippet}</Pop>{/if}
{#if busca}{#await import('./Busca.svelte') then { default: Busca }}<Busca {casas} de={busca?.de} onfecha={() => (busca = null)} />{/await}{/if}
<Recados />

<style>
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
  .achar-topo,
  .embaixo {
    display: none;
  }
  .assunto {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: var(--alvo);
    margin-top: 6px;
    padding: 0 11px;
    border-radius: var(--r);
    color: var(--tinta-2);
    font-size: 13.5px;
    font-weight: 500;
  }
  .assunto:hover {
    background: var(--nevoa);
    color: var(--tinta);
  }
  .assunto.daqui {
    color: var(--tinta);
    font-weight: 600;
  }
  /* A linha à esquerda diz que estas telas moram no assunto de cima. */
  .dentro {
    margin: 2px 0 4px 11px;
    border-left: 1px solid var(--linha);
  }
  .dentro a {
    border-radius: 0 var(--r) var(--r) 0;
  }
  .dentro a[aria-current]::before {
    left: -1px;
    border-radius: 3px;
  }
  .dois {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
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
  .recado {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 12px 6px 24px;
    background: var(--suave);
  }
  .ve {
    display: grid;
    gap: 10px;
  }
  .ve li {
    display: flex;
    gap: 10px;
  }
  .ve .nao {
    padding-top: 12px;
    border-top: 1px solid var(--linha);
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
    .itens {
      display: none;
    }
    .conta,
    .ve-topo {
      display: none;
    }
    .achar-topo {
      display: inline-flex;
    }
    .embaixo {
      display: flex;
    }
    .mais {
      display: block;
      flex: 1;
      color: var(--tinta-2);
      font-size: 11px;
      font-weight: 500;
      text-align: center;
    }
    /* Cada um ocupa o que a palavra pede: Mensalidades não sai pela borda no celular estreito. */
    .embaixo .mais,
    .embaixo a {
      flex: 1 1 auto;
      padding-inline: 2px;
    }
    .embaixo .mais {
      min-width: 0;
    }
    .embaixo a {
      flex-shrink: 0;
      min-width: 44px;
    }
    .mais[aria-current] {
      color: var(--tinta);
      font-weight: 600;
      box-shadow: inset 0 2px var(--ambar);
    }
    .embaixo a {
      flex-direction: column;
      justify-content: center;
      gap: 3px;
      min-height: 58px;
      font-size: 11px;
    }
    .embaixo .n {
      position: absolute;
      top: 6px;
      right: calc(50% - 30px);
      min-width: 17px;
      height: 17px;
      padding: 0 4px;
      font-size: 11px;
    }
    .embaixo a[aria-current]::before {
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
