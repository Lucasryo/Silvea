<script lang="ts">
  import { pal } from '../areas/palavras.svelte';
  import { onMount } from 'svelte';
  import Grupo from '../config/Grupo.svelte';
  import Semana from '../config/Semana.svelte';
  import Lista from '../salas/Lista.svelte';
  import { Catalogo } from '../salas/catalogo.svelte';
  import { recado } from '../nucleo/api';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { liga, rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import { lista } from '../nucleo/texto';
  import type { Id, Paciente } from '../nucleo/tipos';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Osso from '../pecas/novas/Osso.svelte';
  import Pop from '../pecas/Pop.svelte';
  import { buscaCasa, primeiroMarcado } from '../primeiro/busca';
  import Dados from '../primeiro/Dados.svelte';
  import Equipe from '../primeiro/Equipe.svelte';
  import Marcar from '../primeiro/Marcar.svelte';
  import Horas from '../primeiro/Horas.svelte';
  import Nasce from '../primeiro/Nasce.svelte';
  import { diz, ETAPAS, FEITO, feitas, proxima, VAZIA, type Casa, type Etapa } from '../primeiro/passos';
  import Precos from '../primeiro/Precos.svelte';

  /** Seis passos da clínica vazia até o primeiro horário marcado. Cada um se marca sozinho, quando acontece de verdade. */
  const cat = new Catalogo();
  let base = $state.raw<Casa>(VAZIA);
  /** Salas e atendimentos se escrevem no lugar: quem manda neles é o catálogo. */
  const casa = $derived<Casa>(cat.v ? { ...base, salas: cat.v.salas, tipos: cat.v.tipos } : base);
  let veio = $state(false);
  let erro = $state('');
  let ficha = $state.raw<Origem | null>(null);
  let vez = $state(0);
  let excel = $state(false);
  let precos = $state<ReturnType<typeof Precos>>();
  let salvando = $state(false);
  let porDia = $state(false);
  let planilha = $state<Id | null>(null);
  const vivo = $state({ nome: '', lugar: '' });
  const prontas = $derived(feitas(casa));
  const pedida = $derived(ETAPAS.find((e) => e.v === rota.pedacos[1])?.v);
  const falta = $derived(proxima(casa));
  /** Sem passo no endereço: o que falta, ou o fim. */
  const etapa = $derived<Etapa | null>(pedida ?? falta);
  const n = $derived(ETAPAS.findIndex((e) => e.v === etapa));

  async function busca(): Promise<void> {
    try {
      [base] = await Promise.all([buscaCasa(), cat.busca()]);
      if (!vivo.nome) {
        vivo.nome = (casa.dados?.nome as string) ?? '';
        vivo.lugar = (casa.dados?.endereco as string) ?? '';
      }
      veio = true;
      erro = '';
    } catch (e) {
      erro = recado(e);
    }
  }
  onMount(() => {
    void busca();
    // O que se desfaz volta na hora para a lista desta tela.
    return passos.aoVoltar(() => void busca());
  });
  // Quem volta continua de onde parou, e guardar um passo não troca a tela antes da hora.
  $effect(() => {
    if (veio && !pedida && falta) rota.vai(`/comecar/${falta}`, true);
  });
  const vai = (e: Etapa | null): void => {
    rota.vai(e ? `/comecar/${e}` : '/comecar');
    scrollTo({ top: 0 });
  };
  const muda = (m: Partial<Casa>): void => void (base = { ...base, ...m });
  const segue = (): void => vai(proxima(casa, etapa ?? undefined));
  const adiante = (): void => vai(ETAPAS[n + 1]!.v);
  async function salvaPrecos(): Promise<void> {
    if (salvando || !precos) return;
    if (!precos.temPreco()) return adiante();
    salvando = true;
    if (await precos.salva()) segue();
    salvando = false;
  }
  /** O primeiro leva ao passo seguinte. Do segundo em diante, a pessoa está cadastrando vários. */
  function nasceu(p: Paciente, jaTinha = false): void {
    const um = !casa.pacientes;
    if (!jaTinha) muda({ pacientes: casa.pacientes + 1 });
    avisos.mostra(`${p.nome} tem ficha.`);
    if (um) segue();
    else vez++;
  }
  async function fechouHorario(): Promise<void> {
    const antes = casa.marcado;
    const m = await primeiroMarcado().catch(() => null);
    if (!m || antes) return;
    muda({ marcado: m, pacientes: Math.max(1, casa.pacientes) });
    if (feitas(casa).length < ETAPAS.length) return;
    vai(null);
    festa.mostra(`${sessao.clinica!.nome} está funcionando`, `${m.paciente.nome} é o primeiro horário da agenda.`);
  }
  async function entrou(): Promise<void> {
    const antes = casa.pacientes;
    await busca();
    if (!antes && casa.pacientes) avisos.mostra(`Os ${pal.uns} já estão na clínica.`);
  }
  const quando = $derived(casa.marcado ? `${diaFalado(partes(casa.marcado.inicio, sessao.fuso).dia, sessao.hoje)}, ${horaDe(casa.marcado.inicio, sessao.fuso)}` : '');
  const AJUDA: Record<Etapa, string> = $derived({
    dados: sessao.sistema.receita ? pal.receita ? 'Saem no alto e no pé de receita, atestado e recibo.' : 'Saem no alto e no pé de documento, declaração e recibo.' : 'Saem no alto e no pé de declaração, relatório e recibo.',
    salas: 'Toque na palavra para trocar. Tudo isto muda depois, em Configurações.',
    equipe: pal.sozinho ? 'O conselho exige o número em todo papel assinado. Sem ele, ninguém escreve em prontuário.' : 'Cada pessoa entra com a própria senha. Quem atende ganha uma coluna na agenda.',
    precos: 'Deixe em branco o que ainda não sabe e ponha 0 no que não se cobra.',
    pacientes: pal.bicho ? 'O nome do animal e o do tutor já bastam. O resto se completa na consulta.' : 'O nome já basta. O resto se completa na consulta.',
    marcar: casa.marcado ? 'Já está na agenda, e dá para mudar por lá.' : 'Toque numa vaga. Fica na agenda de verdade.',
  });
</script>

<h1 class="so-leitor">Primeiro dia</h1>
{#if erro && !veio}<div class="pagina"><p class="erro" role="alert">{erro} <button class="bt link" onclick={busca}>Tentar de novo</button></p></div>
{:else if !veio}<div class="pagina"><Osso n={6} alto={56} /></div>
{:else}
  <div class="pagina casa">
    <nav aria-label="Os seis passos">
      <p class="conta"><b>{prontas.length} de {ETAPAS.length}</b> {prontas.length === 1 ? 'pronto' : 'prontos'}</p>
      <ol>
        {#each ETAPAS as e, i (e.v)}{const ok = $derived(FEITO[e.v](casa))}
          <li class={{ ok, aqui: e.v === etapa }}><a href="/comecar/{e.v}" aria-current={e.v === etapa ? 'step' : undefined} {@attach liga}><i>{#if ok}<Icone nome="certo" />{:else}{i + 1}{/if}</i><span><b>{e.t}</b><small>{diz(e.v, casa)}</small></span><em>{e.curto}</em></a></li>
        {/each}
      </ol>
      {#if falta}<a class="bt solto sai" href="/hoje" {@attach liga}>Continuar depois</a>{/if}
    </nav>

    <section aria-labelledby="passo">
      {#key etapa}<div class="surge">
        {#if etapa && casa.dados}
          <h2 id="passo">{ETAPAS[n]!.t}</h2>
          <p class="apoio ajuda">{AJUDA[etapa]}</p>
          {#if etapa === 'dados'}<Dados f={casa.dados} eu={pal.sozinho ? casa.atendem.find((a) => a.ativo) : undefined} {vivo} onguardou={(f) => { muda({ dados: f }); if (typeof f.nome === 'string') sessao.veste({ ...sessao.clinica!, nome: f.nome }); segue(); }} />
          {:else if etapa === 'equipe'}<Equipe {casa} onatende={(a) => { muda({ atendem: [...casa.atendem, a] }); void cat.busca(); }} onpessoa={(p) => muda({ equipe: [...casa.equipe, p] })} />
          {:else if etapa === 'salas'}
            <div class="pilha">
              <Horas h={casa.horarios!} dura={casa.tipos.find((t) => t.ativo)?.duracao_min ?? 60} pode={sessao.pode('GerenciarEquipe')} onmudou={(h) => muda({ horarios: h })} />
              {#if porDia}<Grupo titulo="Dia por dia" sub="Puxe a ponta da faixa para mudar a hora"><div class="semana"><Semana v={casa.horarios!.dias} pode={sessao.pode('GerenciarEquipe')} junto={{ pausa: casa.horarios!.pausa ?? null }} onmudou={(h) => muda({ horarios: { ...casa.horarios!, dias: h.dias } })} /></div></Grupo>
              {:else}<button class="bt link dia-a-dia" onclick={() => (porDia = true)}>Ajustar dia por dia</button>{/if}
              {#if !pal.sozinho}<Lista c={cat} q="salas" titulo="Salas" sub="Toque no nome para mudar" um="Nome da sala nova" dica="Outra sala" vazio="Nenhuma sala ainda." minimo={1} porque="A agenda precisa de pelo menos uma" />{/if}
            </div>
          {:else if etapa === 'precos'}<Grupo titulo="Atendimentos" sub="Toque no nome ou no tempo para trocar"><Precos bind:this={precos} c={cat} onsegue={salvaPrecos} atendem={casa.atendem.filter((a) => a.ativo).map((a) => a.id)} /></Grupo>
          {:else if etapa === 'pacientes'}
            {#if planilha}
              <button class="bt solto volta" onclick={() => (planilha = null)}><Icone nome="esq" />Outra planilha</button>
              {#await import('../importar/Uma.svelte')}<Osso n={5} />{:then { default: Uma }}<Uma id={planilha} onmudou={entrou} />{/await}
            {:else}
              <div class="pilha">
                {#if pal.bicho}<div><button class={['bt', 'grande', { tinta: !casa.pacientes }]} onclick={(e) => (ficha = origemDe(e))}>Cadastrar {casa.pacientes ? 'outro' : 'o primeiro'} {pal.um}</button></div>
                {:else}{#await import('../pecas/NovoPaciente.svelte')}<Osso n={3} alto={56} />{:then { default: NovoPaciente }}{#key vez}<NovoPaciente curto forte={!casa.pacientes} botao={casa.pacientes ? 'Cadastrar mais um' : 'Cadastrar e seguir'} onpronto={nasceu} />{/key}{/await}{/if}
                <Grupo titulo="Já tem {pal.uns} em outro lugar?" sub="Você confere antes, e tudo que entra se desfaz">
                  <a class="agora" href="/importar/mudanca?volta=comecar" {@attach liga}><b class="cresce">De outro sistema</b><small>O ZIP inteiro</small></a>
                  <button type="button" class="agora" aria-expanded={excel} onclick={() => (excel = !excel)}><b class="cresce">De uma planilha</b><small>Excel ou CSV</small></button>
                  {#if excel}<div class="excel surge">{#await import('../importar/Traz.svelte') then { default: Traz }}<Traz tipos={['pacientes', 'agenda']} onpronto={(id) => void (planilha = id)} />{/await}</div>{/if}
                </Grupo>
              </div>
            {/if}
          {:else if casa.marcado}<div class="feito"><b>{casa.marcado.paciente.nome}</b><span>{alta(quando)}</span><a href="/agenda" {@attach liga}>Ver na agenda</a></div>
          {:else}<Marcar onfechou={fechouHorario} />{/if}
          {#if etapa !== 'dados'}<div class="pe"><button class="bt" onclick={() => vai(ETAPAS[n - 1]!.v)}>Voltar</button>{#if etapa === 'precos'}{const tem = $derived(precos?.temPreco())}<button class={['bt', 'grande', { tinta: tem }]} disabled={salvando} onclick={salvaPrecos}>{!tem ? 'Seguir sem preço' : ETAPAS.some((e) => e.v !== 'precos' && !FEITO[e.v](casa)) ? 'Salvar e seguir' : 'Salvar e terminar'}</button>{:else if FEITO[etapa](casa)}<button class="bt tinta grande" onclick={segue}>{falta ? 'Seguir' : 'Terminar'}</button>{:else if etapa === 'salas'}<button class="bt tinta grande" disabled={!casa.salas.length} onclick={async () => { if (await cat.muda('salas', cat.em('salas')[0]!, {}, pal.sozinho ? 'Horário conferido.' : 'Salas e horário conferidos.')) segue(); }}>É isso mesmo, seguir</button>{:else if etapa !== 'marcar'}<button class="bt solto" onclick={adiante}>{etapa === 'equipe' && !pal.sozinho && casa.atendem.some((a) => a.ativo) ? 'Só eu, por enquanto' : 'Fazer depois'}</button>{/if}</div>
          {:else if FEITO.dados(casa) && falta}<p class="apoio">Já está completo. <button class="bt link" onclick={segue}>Seguir sem mudar</button></p>{/if}
        {:else}
          <h2 id="passo">A clínica está funcionando</h2>
          <p class="apoio ajuda">{#if ['marcado', 'confirmado'].includes(casa.marcado!.situacao)}{casa.marcado!.paciente.nome} vem {quando.toLowerCase()}.{' '}{/if}O que foi feito aqui muda quando você quiser, em Configurações.</p>
          <div class="fim">{#await import('../pix/Chave.svelte') then { default: Chave }}<Chave nome={String(casa.dados?.nome ?? '')} cidade={String(casa.dados?.cidade ?? '')} />{/await}
          <Grupo titulo="O que vale fazer agora">
            {#if sessao.eu?.usuario.email_confirmado === false}<a class="agora" href="/conta?em=email" {@attach liga}><span class="cresce"><b>Confirmar o seu e-mail</b><small>É por ele que você volta se esquecer a senha.</small></span></a>{/if}
            {#if !pal.sozinho}<a class="agora" href="/equipe" {@attach liga}><span class="cresce"><b>Entregar o acesso à equipe</b><small>Cada pessoa troca a senha e cria o próprio PIN.</small></span></a>{/if}
            <a class="agora" href="/modulos" {@attach liga}><span class="cresce"><b>Escolher os módulos</b><small>Ligue só o que a clínica usa. O resto não aparece.</small></span></a>
            <a class="agora" href="/regras" {@attach liga}><span class="cresce"><b>Conferir as regras</b><small>O que o sistema avisa e o que ele não deixa passar.</small></span></a>
          </Grupo></div>
          <div class="pe"><span></span><a class="bt tinta grande" href="/agenda" {@attach liga}>Abrir a agenda</a></div>
        {/if}
      </div>{/key}
    </section>

    <aside><Nasce {casa} {vivo} />{#if prontas.length && falta}<p class="miudo">Falta {lista(ETAPAS.filter((e) => !prontas.includes(e.v)).map((e) => e.curto.toLowerCase()))}.</p>{/if}</aside>
  </div>
{/if}
{#if ficha}<Pop capa="paciente" titulo="Novo {pal.um}" sub="O resto se completa na consulta." de={ficha} largura={420} onfecha={() => (ficha = null)}>{#snippet children(fecha)}{#await import('../pecas/NovoPaciente.svelte') then { default: NovoPaciente }}<NovoPaciente onpronto={(p, jaTinha) => { fecha(); nasceu(p, jaTinha); }} />{/await}{/snippet}</Pop>{/if}

<style>
  .casa {
    display: grid;
    grid-template-columns: 236px minmax(0, 620px) minmax(280px, 340px);
    gap: 36px;
    align-items: start;
    justify-content: space-between;
  }
  nav,
  aside {
    position: sticky;
    top: 80px;
  }
  .conta {
    margin-bottom: 10px;
    color: var(--tinta-2);
  }
  b {
    font-weight: 600;
  }
  .conta b {
    color: var(--tinta);
  }
  li {
    position: relative;
  }
  /* O fio que liga os passos enche de âmbar até onde a clínica já chegou. */
  li:not(:last-child)::after {
    content: '';
    position: absolute;
    top: 38px;
    bottom: -8px;
    left: 20px;
    width: 2px;
    background: linear-gradient(var(--cor), var(--cor)) no-repeat top / 100% 0 var(--linha);
    transition: background-size 420ms var(--curva);
  }
  li.ok:not(:last-child)::after {
    background-size: 100% 100%;
  }
  li a {
    display: flex;
    gap: 12px;
    padding: 8px;
    border-radius: var(--r);
    color: inherit;
    text-decoration: none;
  }
  li a:hover {
    background: var(--nevoa);
  }
  .aqui a {
    background: var(--suave);
  }
  li i {
    z-index: 1;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    flex: none;
    border: 1.5px solid var(--linha-forte);
    border-radius: 50%;
    background: var(--papel);
    font-size: 12.5px;
    font-style: normal;
    font-weight: 600;
    transition: background-color 280ms, border-color 280ms;
  }
  .aqui i {
    border-color: var(--cor);
    color: var(--tinta);
  }
  .ok i {
    border-color: var(--cor);
    background: var(--cor);
    color: var(--sobre-cor);
  }
  li b,
  li small {
    display: block;
  }
  li small {
    color: var(--tinta-2);
    font-size: 12.5px;
  }
  em {
    display: none;
  }
  .sai {
    margin-top: 14px;
  }
  h2 {
    font-size: 22px;
    letter-spacing: -0.025em;
  }
  .ajuda {
    margin: 4px 0 20px;
  }
  .semana {
    padding: 14px 16px 10px;
  }
  .dia-a-dia {
    justify-self: start;
    margin-top: -4px;
  }
  .volta {
    margin-bottom: 12px;
  }
  .pe {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    margin-top: 22px;
  }
  .casa :global(.grande) {
    min-height: var(--alvo-g);
    padding-inline: 22px;
  }
  .feito {
    display: grid;
    gap: 2px;
    padding: 16px;
    border-radius: var(--r-g);
    background: var(--feito-suave);
  }
  .feito a {
    justify-self: start;
    margin-top: 6px;
    color: var(--link);
    font-weight: 600;
  }
  .fim {
    display: grid;
    gap: 16px;
  }
  .agora {
    display: flex;
    width: 100%;
    text-align: left;
    align-items: center;
    gap: 12px;
    min-height: 58px;
    padding: 9px 14px;
    color: inherit;
    text-decoration: none;
  }
  .agora + .agora {
    border-top: 1px solid var(--linha);
  }
  .excel {
    border-top: 1px solid var(--linha);
  }
  .agora:hover {
    background: var(--nevoa);
  }
  .agora b,
  .agora small {
    display: block;
  }
  .agora small {
    color: var(--tinta-2);
    font-size: 13px;
  }
  aside .miudo {
    padding: 10px 4px;
  }
  @media (max-width: 1320px) {
    .casa {
      grid-template-columns: 220px minmax(0, 1fr);
    }
    aside {
      position: static;
      grid-column: 2;
      max-width: 420px;
    }
  }
  /* No celular os passos viram uma faixa no alto. */
  @media (max-width: 900px) {
    .casa {
      grid-template-columns: minmax(0, 1fr);
      gap: 20px;
    }
    nav {
      position: static;
    }
    .conta,
    .sai,
    li span {
      display: none;
    }
    ol {
      display: grid;
      grid-template-columns: repeat(6, minmax(0, 1fr));
    }
    li a {
      flex-direction: column;
      align-items: center;
      gap: 5px;
      min-height: 60px;
      padding: 6px 2px;
    }
    em {
      display: block;
      font-size: 11.5px;
      font-style: normal;
      font-weight: 550;
    }
    li:not(:last-child)::after {
      top: 19px;
      right: calc(-50% + 16px);
      bottom: auto;
      left: calc(50% + 16px);
      width: auto;
      height: 2px;
      background-size: 0 100%;
    }
    aside {
      grid-column: 1;
      max-width: none;
    }
  }
</style>
