<script lang="ts">
  import type { Component } from 'svelte';
  import { agenda } from './agenda/estado.svelte';
  import { liga, rota } from './nucleo/rota.svelte';
  import { conversas } from './nucleo/conversas.svelte';
  import { pedidos } from './nucleo/pedidos.svelte';
  import { sessao } from './nucleo/sessao.svelte';
  import type { Tela } from './nucleo/telas';
  import { horaDe } from './nucleo/tempo';
  import { plural, primeiro } from './nucleo/texto';
  import type { Clinica, Eu } from './nucleo/tipos';
  import Busca, { type Acao } from './menu/Busca.svelte';
  import Perfil from './menu/Perfil.svelte';
  import Espia from './pecas/Espia.svelte';
  import Gota from './pecas/Gota.svelte';
  import Icone from './pecas/Icone.svelte';
  import { origemDe, type Origem } from './pecas/lugar';
  import NovoPaciente from './pecas/NovoPaciente.svelte';
  import Pop from './pecas/Pop.svelte';
  import Rosto from './pecas/Rosto.svelte';
  import Selo from './pecas/Selo.svelte';
  import Vazio from './pecas/Vazio.svelte';

  const { telas, atual, eu, clinica }: { telas: Tela[]; atual: Tela | undefined; eu: Eu; clinica: Clinica } = $props();

  let Atual = $state.raw<Component | null>(null);
  let raiz = $state('');
  let falhou = $state(false);
  $effect(() => {
    const t = atual;
    if (!t) return;
    falhou = false;
    t.carrega().then(
      (m) => {
        if (t !== atual) return;
        Atual = m.default;
        raiz = t.raiz;
      },
      () => (falhou = t === atual),
    );
  });
  $effect(() => {
    if (!sessao.pode('VerAgenda')) return;
    agenda.liga();
    return () => agenda.desliga();
  });
  $effect(() => {
    conversas.liga();
    return () => conversas.desliga();
  });

  let pop = $state<{ q: 'mais' | 'busca' | 'criar' | 'sino' | 'perfil' | 'ficha'; de?: Origem } | null>(null);
  const abre = (q: NonNullable<typeof pop>['q'], e?: Event): void => void (pop = { q, ...(e && { de: origemDe(e) }) });

  const meu = $derived(eu.usuario.profissional_id);
  const hoje = $derived(agenda.doDia(sessao.hoje));
  const esperando = $derived(hoje.filter((c) => c.situacao === 'chegou' && (!meu || c.profissional_id === meu)));
  const proximos = $derived(hoje.filter((c) => (c.situacao === 'chegou' || c.situacao === 'confirmado' || c.situacao === 'marcado') && (!meu || c.profissional_id === meu)).slice(0, 3));
  const conta = (r: string): number => (r === 'agenda' && !meu ? esperando.length : r === 'atendimento' && meu ? esperando.length : r === 'interno' ? conversas.novos : 0);
  const comNovos = $derived((conversas.canais ?? []).filter((c) => c.novos && c.id !== conversas.aberta));
  const sinos = $derived(agenda.chegadas.length + comNovos.length);

  const acoes = $derived<Acao[]>([
    ...(sessao.pode('EditarAgenda') ? [{ nome: 'Novo agendamento', icone: 'agenda' as const, faz: () => { pedidos.marcar = { paciente: null }; rota.vai('/agenda'); } }] : []),
    ...(sessao.pode('EditarPaciente') ? [{ nome: 'Nova ficha de paciente', icone: 'pessoa' as const, faz: () => abre('ficha') }] : []),
    ...(sessao.pode('Prescrever') ? [{ nome: 'Nova receita', icone: 'receita' as const, faz: () => { pedidos.receita = null; rota.vai('/receita'); } }] : []),
  ]);
  const busca = $derived(sessao.tem('busca_geral'));
  /** No celular cabem poucos: o que passar vai para Mais, para o alvo não encolher. */
  const noMenu = $derived(telas.filter((t) => t.dentro === undefined));
  const aqui = (t: Tela): 'page' | undefined => (t === atual || (atual?.dentro && atual.dentro === t.raiz) ? 'page' : undefined);
  const naBarra = $derived(noMenu.length > 4 ? noMenu.slice(0, 3) : noMenu);
  const resto = $derived(noMenu.slice(naBarra.length));
  function tecla(e: KeyboardEvent): void {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && busca && !document.querySelector('dialog[open]')) {
      e.preventDefault();
      abre('busca');
    }
  }
</script>

<svelte:window onkeydown={tecla} />
<a class="pula" href="#tela">Pular para a tela</a>
<div class="moldura">
  <nav class="menu sem-papel" aria-label="Menu">
    <div class="marca linha"><Selo {clinica} /><strong class={{ longo: clinica.nome.length > 13 }}>{clinica.nome}</strong></div>
    {#if busca}<button class="busca" onclick={(e) => abre('busca', e)}><Icone nome="busca" /><span class="cresce">Buscar</span><kbd>Ctrl K</kbd></button>{/if}
    <ul>
      {#each noMenu as t (t.raiz)}
        {const n = $derived(conta(t.raiz))}
        <li>
          <Espia>
            <a href="/{t.raiz}" {@attach liga} aria-current={aqui(t)}>
              <Icone nome={t.icone} /><span class="cresce">{t.nome}</span>{#if n}<b class="n" aria-label={t.raiz === 'interno' ? plural(n, 'recado novo', 'recados novos') : `${plural(n, 'pessoa', 'pessoas')} na recepção`}>{n}</b>{/if}
            </a>
            {#snippet cartao()}
              {#if t.raiz === 'agenda' || t.raiz === 'atendimento'}
                <h3>{esperando[0] ? `${primeiro(esperando[0].paciente.nome)} já está na recepção` : proximos[0] ? `${primeiro(proximos[0].paciente.nome)} é a próxima pessoa` : 'Ninguém esperando'}</h3>
                <ul class="prox">
                  {#each proximos as c, i (c.id)}<li class="linha sobe" style:--i={i}><Rosto nome={c.paciente.nome} t={34} /><span><b>{c.paciente.nome}</b><small>{horaDe(c.inicio, sessao.fuso)}, {c.situacao === 'chegou' ? 'já chegou' : c.situacao === 'confirmado' ? 'confirmou' : 'a confirmar'}</small></span></li>{/each}
                </ul>
              {:else if t.raiz === 'receita'}<h3>Receita por escrito do seu jeito</h3><p class="apoio">Escreva como fala, e a dose, as vezes e os dias se arrumam sozinhos.</p>
              {:else if t.diz}<h3>{t.nome}</h3><p class="apoio">{t.diz}</p>
              {:else}<h3>{plural(eu.modulos.length, 'módulo ligado', 'módulos ligados')} para você</h3><p class="apoio">Ligue só o que a clínica usa.</p>{/if}
            {/snippet}
          </Espia>
        </li>
      {/each}
    </ul>
    <div class="base">
      <div class="linha">
        {#if acoes.length}<button class="bt tinta cresce" onclick={(e) => abre('criar', e)}><Icone nome="mais" t={18} />Criar</button>{/if}
        <button class={['bt so sino', { cresce: !acoes.length }]} aria-label={sinos ? `Avisos: ${sinos}` : 'Avisos'} onclick={(e) => abre('sino', e)}><Icone nome="sino" />{#if sinos}<b>{sinos}</b>{/if}</button>
      </div>
      <button class="eu linha" onclick={(e) => abre('perfil', e)}>
        <Rosto nome={eu.usuario.nome} vivo={sessao.ligado} /><span class="cresce"><b class="corta">{eu.usuario.nome}</b><small>{sessao.ligado ? 'Ao vivo' : 'Reconectando'}</small></span>
      </button>
      <p class="feito linha"><Gota t={14} />feito com silvea</p>
    </div>
  </nav>

  <main id="tela" tabindex="-1">
    {#if clinica.suspensa}<p class="so-leitura sem-papel" role="status"><Icone nome="cadeado" t={18} />A clínica está só para leitura. Nada se perdeu: dá para ler, imprimir e baixar.</p>{/if}
    {#if falhou}
      <Vazio titulo="A tela não abriu" texto="Pode ser a internet."><button class="bt tinta" onclick={() => location.reload()}>Tentar de novo</button></Vazio>
    {:else if Atual && raiz === atual?.raiz}{#key raiz}<Atual />{/key}{/if}
  </main>

  <nav class="barra sem-papel" aria-label="Menu">
    {#each naBarra as t (t.raiz)}
      {const n = $derived(conta(t.raiz))}
      <a href="/{t.raiz}" {@attach liga} aria-current={aqui(t)}><Icone nome={t.icone} t={22} />{t.nome}{#if n}<b class="n">{n}</b>{/if}</a>
    {/each}
    {#if resto.length}<button aria-current={resto.some(aqui) ? 'page' : undefined} onclick={(e) => abre('mais', e)}><Icone nome="menu" t={22} />Mais</button>{/if}
    <button onclick={(e) => abre(busca ? 'busca' : 'criar', e)}><Icone nome={busca ? 'busca' : 'mais'} t={22} />{busca ? 'Buscar' : 'Criar'}</button>
    <button onclick={(e) => abre('perfil', e)}><Rosto nome={eu.usuario.nome} t={24} />Eu</button>
  </nav>
</div>

{#if pop?.q === 'busca'}
  <Busca {telas} {acoes} de={pop.de} onfecha={() => pop?.q === 'busca' && (pop = null)} />
{:else if pop?.q === 'mais'}
  <Pop titulo="Mais telas" de={pop.de} largura={320} onfecha={() => pop?.q === 'mais' && (pop = null)}>
    {#snippet children(fecha)}
      <div class="lista">{#each resto as t, i (t.raiz)}<button class="sobe" style:--i={i} data-foco={i === 0 || undefined} onclick={() => { fecha(); rota.vai(`/${t.raiz}`); }}><Icone nome={t.icone} />{t.nome}</button>{/each}</div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'perfil'}
  <Perfil {eu} de={pop.de} onfecha={() => (pop = null)} />
{:else if pop?.q === 'ficha'}
  <Pop titulo="Ficha nova" sub="O nome já basta para começar." tipo="centro" largura={440} de={pop.de} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}<NovoPaciente onpronto={(p) => { fecha(); rota.vai(`/pacientes/${p.id}`); }} />{/snippet}
  </Pop>
{:else if pop?.q === 'criar'}
  <Pop titulo="Criar" limpo largura={300} de={pop.de} onfecha={() => pop?.q === 'criar' && (pop = null)}>
    {#snippet children(fecha)}
      <div class="lista">
        {#each acoes as a, i (a.nome)}<button class="sobe" style:--i={i} data-foco={i === 0 || undefined} onclick={() => { fecha(); setTimeout(a.faz, 160); }}><Icone nome={a.icone} />{a.nome}</button>{/each}
      </div>
    {/snippet}
  </Pop>
{:else if pop?.q === 'sino'}
  <Pop titulo="Avisos" sub={agenda.chegadas.length ? 'Quem chegou desde que você abriu o sistema.' : ''} largura={360} de={pop.de} onfecha={() => (pop = null)}>
    {#snippet children(fecha)}
      {#if comNovos.length}
        <div class="lista novos">
          {#each comNovos as c, i (c.id)}<button class="sobe" style:--i={i} onclick={() => { fecha(); rota.vai(`/interno?c=${c.id}`); }}><Icone nome="conversa" /><span class="cresce corta">{conversas.nome(c)}<small class="corta">{c.ultimo?.texto ?? ''}</small></span><b class="n">{c.novos}</b></button>{/each}
        </div>
      {/if}
      {#if agenda.chegadas.length}
        <ul class="prox">
          {#each agenda.chegadas as c, i (c.id)}
            <li class="linha sobe" style:--i={i}><Rosto nome={c.nome} /><span class="cresce"><b>{c.nome}</b><small>Chegou às {horaDe(c.quando, sessao.fuso)}</small></span>
              <button class="bt solto so" aria-label="Tirar {c.nome} dos avisos" onclick={() => (agenda.chegadas = agenda.chegadas.filter((x) => x.id !== c.id))}><Icone nome="certo" /></button></li>
          {/each}
        </ul>
        <button class="bt todo" style:margin-top="12px" onclick={() => { agenda.chegadas = []; fecha(); }}>Já vi todos</button>
      {:else if !comNovos.length}<p class="apoio">Nenhum aviso agora. Quando alguém chegar na recepção, aparece aqui.</p>{/if}
    {/snippet}
  </Pop>
{/if}

<style>
  .so-leitura {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 24px;
    background: var(--atencao-suave);
    color: var(--atencao);
    font-weight: 600;
  }
  .pula {
    position: fixed;
    left: 12px;
    top: -60px;
    z-index: 20;
    padding: 12px 18px;
    border-radius: 12px;
    background: var(--tinta);
    color: #fff;
    font-weight: 600;
  }
  .pula:focus {
    top: 12px;
  }
  .moldura {
    display: grid;
    grid-template-columns: 232px minmax(0, 1fr);
    min-height: 100dvh;
  }
  .menu {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    height: 100dvh;
    padding: 26px 16px 18px;
    border-right: 1px solid var(--linha);
    overflow-y: auto;
  }
  .longo {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    font-size: 15px;
    line-height: 1.2;
  }
  .marca {
    padding: 0 8px 20px;
    font-size: 17px;
  }
  .busca {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    flex: none;
    margin-bottom: 14px;
    padding: 0 8px 0 12px;
    border: 1px solid var(--linha);
    border-radius: 12px;
    color: var(--tinta-2);
  }
  .busca:hover {
    border-color: var(--linha-forte);
  }
  kbd {
    padding: 3px 7px;
    border-radius: 8px;
    background: var(--nevoa);
    font: 500 12px Onest, sans-serif;
  }
  .menu > ul {
    display: grid;
    gap: 2px;
  }
  .menu a {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 0 12px;
    border-radius: 12px;
    color: var(--tinta-2);
    font-weight: 500;
    transition: background-color 180ms;
  }
  .menu a:hover {
    background: var(--nevoa);
  }
  .menu a[aria-current] {
    background: var(--suave);
    color: var(--link);
    font-weight: 600;
  }
  .n {
    display: grid;
    place-items: center;
    min-width: 21px;
    height: 21px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--feito-suave);
    color: var(--feito);
    font-size: 12px;
    font-weight: 600;
  }
  .base {
    display: grid;
    gap: 12px;
    margin-top: auto;
    padding-top: 20px;
  }
  .sino {
    position: relative;
  }
  .sino b {
    position: absolute;
    right: -5px;
    top: -5px;
    display: grid;
    place-items: center;
    min-width: 20px;
    height: 20px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--ambar);
    font-size: 12px;
    animation: pulo 480ms var(--curva);
  }
  @keyframes pulo {
    from {
      transform: scale(0.2);
    }
    55% {
      transform: scale(1.25);
    }
  }
  .eu {
    min-height: 48px;
    padding: 4px 8px;
    border-radius: 12px;
  }
  .eu:hover {
    background: var(--nevoa);
  }
  .eu b,
  .prox b {
    display: block;
    font-weight: 600;
  }
  .eu span {
    min-width: 0;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .feito {
    padding: 0 10px;
    gap: 7px;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .prox {
    display: grid;
    gap: 10px;
    margin-top: 12px;
  }
  .lista {
    margin: 4px -10px -10px;
  }
  .lista button {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    min-height: 50px;
    padding: 0 12px;
    border-radius: 12px;
    font-weight: 600;
  }
  .novos {
    margin: 0 -10px 10px;
  }
  .lista button span {
    text-align: left;
  }
  .lista button small {
    font-weight: 400;
  }
  .lista button:hover {
    background: var(--nevoa);
  }
  main {
    min-width: 0;
    outline: none;
  }
  .barra {
    display: none;
  }
  @media (max-width: 900px) {
    .moldura {
      display: block;
      padding-bottom: calc(66px + env(safe-area-inset-bottom));
    }
    .menu {
      display: none;
    }
    .barra {
      position: fixed;
      inset: auto 0 0;
      z-index: 10;
      display: flex;
      padding: 4px 4px env(safe-area-inset-bottom);
      border-top: 1px solid var(--linha);
      background: #fff;
    }
    .barra > * {
      position: relative;
      /* Nome comprido ganha mais lugar que o curto: no de 390 px, partes iguais encostavam um no outro. */
      flex: 1 1 auto;
      padding: 0 2px;
      display: grid;
      justify-items: center;
      align-content: center;
      gap: 3px;
      min-height: 60px;
      min-width: 0;
      border-radius: 12px;
      color: var(--tinta-2);
      font-size: 11.5px;
      font-weight: 600;
    }
    .barra [aria-current] {
      color: var(--link);
      background: var(--suave);
    }
    .barra .n {
      position: absolute;
      top: 4px;
      left: calc(50% + 8px);
      min-width: 18px;
      height: 18px;
    }
  }
  @media print {
    .moldura,
    main {
      display: block;
      min-height: 0;
      padding: 0;
    }
  }
</style>
