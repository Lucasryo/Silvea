<script lang="ts">
  import { contada, legenda } from '../areas/legenda.svelte';
  import { pal } from '../areas/palavras.svelte';
  import { agenda } from '../agenda/estado.svelte';
  import { consultasDe } from '../atendimento/linha';
  import { le, recado } from '../nucleo/api';
  import { comeca } from '../atendimento/comeca.svelte';
  import { passos } from '../desfazer/passos.svelte';
  import { avisos, festa } from '../nucleo/avisos.svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { aoVivo, sessao } from '../nucleo/sessao.svelte';
  import type { videosDeHoje } from '../video/dia.svelte';
  import { alta, diaFalado, duracao, horaDe, partes } from '../nucleo/tempo';
  import { plural } from '../nucleo/texto';
  import type { Compromisso, PacienteCurto, PassoDaLinha, Situacao } from '../nucleo/tipos';
  import { origemDe, type Origem } from '../pecas/lugar';
  import Pessoa from '../pecas/Pessoa.svelte';
  import Pop from '../pecas/Pop.svelte';
  import Rosto from '../pecas/Rosto.svelte';
  import Chamar from '../sala/Chamar.svelte';

  /**
   * O dia de quem atende, numa lista só: quem está com você, quem espera, quem ainda vem. Um toque começa a consulta.
   * Serve à tela Hoje e à tela Atendimento. Sem agenda própria, mostra o dia da clínica inteira.
   */
  interface EmAberto { id: string; paciente_id: string; paciente: string; compromisso_id: string | null; comecou_em: string }
  /** `inicio` é a tela Atendimento: no dia vazio, a busca já vem aberta. */
  const { onabre, inicio = false }: { onabre: (c: Compromisso, de: Origem) => void; inicio?: boolean } = $props();
  const meu = $derived(sessao.eu?.usuario.profissional_id);
  const atende = $derived(Boolean(meu) && sessao.pode('EditarProntuario'));
  const hoje = $derived(agenda.doDia(sessao.hoje).filter((c) => !meu || c.profissional_id === meu));
  const chegou = (c: Compromisso): string => c.chegou_em ?? c.inicio;
  const fila = $derived([
    ...hoje.filter((c) => c.situacao === 'atendimento'),
    ...hoje.filter((c) => c.situacao === 'chegou').sort((a, b) => (chegou(a) < chegou(b) ? -1 : 1)),
    ...hoje.filter((c) => c.situacao === 'confirmado' || c.situacao === 'marcado'),
  ]);
  const feitos = $derived(hoje.filter((c) => c.situacao === 'finalizado'));
  const aqui = (c: Compromisso | undefined): boolean => c?.situacao === 'atendimento' || c?.situacao === 'chegou';
  /** Quem já entrou na sala de vídeo. Sem o módulo, nada disto baixa. */
  let videos = $state.raw<typeof videosDeHoje | null>(null);
  $effect(() => {
    if (!sessao.tem('telemedicina')) return;
    let solta: (() => void) | undefined, saiu = false;
    void import('../video/dia.svelte').then((m) => { if (!saiu) [videos, solta] = [m.videosDeHoje, m.videosDeHoje.segue()]; }, () => {});
    return () => { saiu = true; solta?.(); };
  });
  const longe = (c: Compromisso): string => (!videos || c.situacao === 'finalizado' || !c.por_video ? '' : videos.itens.get(c.id)?.na_sala ? '. Já está na sala de vídeo' : /v[ií]deo/i.test(agenda.nomeTipo(c.tipo_id)) ? '' : '. Por vídeo');
  let verFeitos = $state(false);
  let indo = $state('');
  let busca = $state<Origem | null>(null);
  let novo = $state.raw<{ nome: string; de: Origem } | null>(null);
  const livre = $derived(agenda.pronta && !fila.length);
  /** Uma janela por vez: a de agora sai antes de a próxima nascer. */
  const depois = (f: () => void): void => void setTimeout(f, 150);
  let antes = $state<{ nome: string; passos: PassoDaLinha[]; de: Origem } | null>(null);
  /** O que ficou aberto sem horário de hoje na lista: encaixe, ou de outro dia. Sem isto, ninguém lembra de encerrar. */
  let abertos = $state.raw<EmAberto[]>([]);
  const soltos = $derived(abertos.filter((a) => !fila.some((c) => c.id === a.compromisso_id)));
  const lerAbertos = (): void => void (atende && le<{ itens: EmAberto[] }>('/atendimentos/abertos').then((r) => (abertos = r.itens), () => {}));
  $effect(() => {
    if (!atende) return;
    void passos.vez;
    lerAbertos();
    const soltas = [aoVivo.ouve('atendimento', lerAbertos), aoVivo.ouve('recarregue', lerAbertos)];
    return () => soltas.forEach((s) => s());
  });
  /** Quem tem agenda e não escreve prontuário, como a enfermagem, dá o passo do dia aqui, sem abrir o horário. */
  const PASSO: Partial<Record<Situacao, [Situacao, string]>> = { marcado: ['chegou', 'Chegou'], confirmado: ['chegou', 'Chegou'], chegou: ['atendimento', 'Atender'], atendimento: ['finalizado', 'Terminei'] };
  const passo = (c: Compromisso): [Situacao, string] | undefined => (meu && !atende && sessao.pode('MovimentarFila') ? PASSO[c.situacao] : undefined);
  async function anda(c: Compromisso, para: Situacao): Promise<void> {
    if (indo) return;
    indo = c.id;
    if ((await agenda.passa(c.id, para)) && para === 'finalizado') festa.mostra('Atendimento feito', c.paciente.nome);
    indo = '';
  }
  const minutos = (q: string): number => Math.max(0, Math.floor((sessao.agora - Date.parse(q)) / 60_000));
  const estado = (c: Compromisso): string =>
    c.situacao === 'atendimento' ? (minutos(c.comecou_em ?? c.inicio) ? `com você há ${duracao(minutos(c.comecou_em ?? c.inicio))}` : 'acabou de entrar')
    : c.situacao === 'chegou' ? (minutos(chegou(c)) ? `${pal.espera} há ${duracao(minutos(chegou(c)))}` : 'acabou de chegar')
    : c.situacao === 'finalizado' ? 'atendido'
    : c.atraso_min ? `avisou que atrasa ${c.atraso_min} min`
    : c.situacao === 'confirmado' ? 'confirmou' : 'ainda não confirmou';

  async function abre(corpo: { compromisso_id: string } | { paciente_id: string }, chave: string, de?: Origem): Promise<void> {
    if (indo) return;
    indo = chave;
    await comeca.abre(corpo, de);
    indo = '';
  }
  async function historico(paciente: string, nome: string, de: Origem): Promise<void> {
    try {
      const passos = await consultasDe(paciente);
      if (passos.length) antes = { nome, passos, de };
      else avisos.mostra(`Nenhuma ${pal.ato} anterior`);
    } catch (e) {
      avisos.ruim(recado(e));
    }
  }
</script>

{#snippet pessoa(c: Compromisso, i: number)}
  {const primeira = $derived(i === 0 && aqui(c))}
  <li class={['sobe', { primeira, feito: c.situacao === 'finalizado' }]} style:--i={Math.min(i, 10)}>
    <button class="hora" aria-label="Horário das {horaDe(c.inicio, sessao.fuso)}, {c.paciente.nome}" onclick={(e) => onabre(c, origemDe(e))}>{horaDe(c.inicio, sessao.fuso)}</button>
    <Rosto nome={c.paciente.nome} t={primeira ? 48 : 34} vivo={primeira} />
    <div class="cresce">
      <b><Pessoa id={c.paciente.id} nome={c.paciente.nome} /></b>
      <small>{legenda.dono.has(c.paciente.id) ? `${alta(legenda.dono.get(c.paciente.id)!)}. ` : ''}{agenda.nomeTipo(c.tipo_id)}{contada(c.id) ? ` ${contada(c.id)}` : ''}, {estado(c)}{longe(c)}{!meu ? `. ${agenda.prof(c.profissional_id)?.curto ?? ''}` : ''}</small>
      {#if c.nota && c.situacao !== 'finalizado'}<small class="nota">{c.nota}</small>{/if}
      <Chamar {c} />
    </div>
    {#if sessao.pode('VerProntuario')}<button class="bt solto antes" onclick={(e) => historico(c.paciente.id, c.paciente.nome, origemDe(e))}>Anteriores</button>{/if}
    {#if atende && c.situacao !== 'finalizado'}<button class={['bt', { tinta: primeira }]} disabled={indo === c.id} aria-label="{c.situacao === 'atendimento' ? 'Continuar com' : 'Atender'} {c.paciente.nome}" onclick={(e) => abre({ compromisso_id: c.id }, c.id, origemDe(e))}>{c.situacao === 'atendimento' ? 'Continuar' : 'Atender'}</button>
    {:else if passo(c)}{const x = $derived(passo(c)!)}<button class={['bt', { tinta: primeira }]} aria-label="{x[1]}, {c.paciente.nome}" onclick={() => void anda(c, x[0])}>{x[1]}</button>{/if}
  </li>
{/snippet}

<section class="cartao" aria-label={meu ? 'Seu dia' : 'O dia'}>
  <header>
    <h2>{meu ? 'Seu dia' : 'O dia da clínica'}{#if hoje.length}<small>{fila.length ? plural(fila.length, `${pal.um} pela frente`, `${pal.uns} pela frente`) : soltos.length ? plural(soltos.length, 'sem encerrar', 'sem encerrar') : 'todos atendidos'}</small>{/if}</h2>
    {#if atende ? !livre : sessao.pode('VerProntuario')}<button class="bt solto" onclick={(e) => (busca = origemDe(e))}>{pal.bicho ? 'Outro animal' : 'Outra pessoa'}</button>{/if}
  </header>
  {#if livre && atende}
    {#await import('./Livre.svelte') then { default: Livre }}<Livre atendidos={feitos.length} abertas={soltos.length} busca={inicio} {indo} {onabre} onatende={(p, de) => void abre({ paciente_id: p }, p, de)} onprocura={(de) => (busca = de)} onnovo={(nome, de) => (novo = { nome, de })} />{/await}
  {:else if livre}<p class="livre apoio">{hoje.length ? 'Você atendeu todo mundo de hoje. Se alguém encaixar, aparece aqui na hora.' : 'Ninguém marcado para hoje. Quando marcarem, aparece aqui.'}</p>{/if}
  <ul>{#each fila as c, i (c.id)}{@render pessoa(c, i)}{/each}</ul>
  {#if soltos.length}
    <h3 class="soltos">Abertos sem encerrar</h3>
    <ul>{#each soltos as a, i (a.id)}{const d = $derived(partes(a.comecou_em, sessao.fuso).dia)}
      <li class="sobe" style:--i={Math.min(i, 10)}>
        <span class="hora">{horaDe(a.comecou_em, sessao.fuso)}</span><Rosto nome={a.paciente} t={34} />
        <div class="cresce"><b><Pessoa id={a.paciente_id} nome={a.paciente} /></b><small>{d === sessao.hoje ? 'Começou hoje, sem horário marcado' : `Começou ${diaFalado(d, sessao.hoje)}`}. Falta encerrar</small></div>
        <button class="bt" aria-label="Continuar com {a.paciente}" onclick={() => rota.vai(`/atendimento/${a.id}`)}>Continuar</button>
      </li>{/each}</ul>
  {/if}
  {#if feitos.length}
    <button class="mais" aria-expanded={verFeitos} onclick={() => (verFeitos = !verFeitos)}>{verFeitos ? 'Esconder' : 'Ver'} {plural(feitos.length, 'já atendido', 'já atendidos')}</button>
    {#if verFeitos}<ul>{#each feitos as c, i (c.id)}{@render pessoa(c, i)}{/each}</ul>{/if}
  {/if}
</section>

{#if busca}
  <Pop titulo="Quem você vai atender?" de={busca} largura={420} onfecha={() => (busca = null)}>
    {#snippet children(fecha)}
      {#await import('../pecas/AchaPaciente.svelte') then { default: AchaPaciente }}<AchaPaciente rotulo="Nome ou telefone" escolhido={null} foco onescolhe={(x: PacienteCurto | null) => { if (!x) return; const de = busca!; fecha(); depois(() => void (atende ? abre({ paciente_id: x.id }, x.id, de) : historico(x.id, x.nome_social ?? x.nome, de))); }} onnovo={atende && sessao.pode('EditarPaciente') ? (nome: string) => { const de = busca!; fecha(); depois(() => (novo = { nome, de })); } : undefined} />{/await}
    {/snippet}
  </Pop>
{/if}
{#if novo}
  {const n = $derived(novo)}
  <Pop capa="paciente" titulo={pal.bicho ? 'Novo animal' : 'Nova ficha'} sub={pal.bicho ? 'O nome do animal e o do tutor já bastam.' : 'O nome já basta para começar.'} de={n.de} largura={420} onfecha={() => (novo = null)}>
    {#snippet children(fecha)}{#await import('../pecas/NovoPaciente.svelte') then { default: NovoPaciente }}<NovoPaciente nome={n.nome} onpronto={(p) => { const de = n.de; fecha(); depois(() => void abre({ paciente_id: p.id }, p.id, de)); }} />{/await}{/snippet}
  </Pop>
{/if}
{#if antes}
  {const x = $derived(antes)}
  {#await import('../atendimento/PopUltima.svelte') then { default: PopUltima }}<PopUltima nome={x.nome} passos={x.passos} de={x.de} leitura onfecha={() => (antes = null)} onpuxa={() => {}} onmarcas={() => {}} />{/await}
{/if}

<style>
  section {
    overflow: hidden;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 14px 12px 24px;
  }
  h2 {
    font-size: 16px;
  }
  h2 small {
    display: inline;
    margin-left: 10px;
    font-weight: 400;
    letter-spacing: 0;
  }
  li {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 58px;
    padding: 8px 14px 8px 14px;
    border-top: 1px solid var(--linha);
  }
  .primeira {
    padding-block: 16px;
    background: var(--ambar-suave);
  }
  .primeira b {
    font-size: 17px;
    letter-spacing: -0.02em;
  }
  .primeira .tinta {
    min-height: 44px;
    padding: 0 26px;
    font-size: 14px;
  }
  .primeira :global(.chamar) {
    margin-top: 8px;
  }
  .hora {
    min-width: 54px;
    min-height: var(--alvo);
    padding: 0 10px;
    border-radius: var(--r-p);
    color: var(--tinta-2);
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .hora:hover {
    background: var(--linha);
  }
  .cresce {
    min-width: 0;
  }
  header .bt {
    white-space: nowrap;
  }
  b {
    font-weight: 600;
  }
  small {
    display: block;
    color: var(--tinta-2);
    font-size: 13px;
  }
  .nota {
    color: var(--tinta);
  }
  .feito b {
    font-weight: 500;
    color: var(--tinta-2);
  }
  .soltos {
    padding: 14px 24px 6px;
    border-top: 1px solid var(--linha);
    font-size: 13px;
    font-weight: 600;
  }
  .livre {
    padding: 4px 24px 18px;
  }
  .mais {
    width: 100%;
    min-height: var(--alvo-g);
    padding: 0 24px;
    text-align: left;
    border-top: 1px solid var(--linha);
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 500;
  }
  .mais:hover {
    background: var(--nevoa);
  }
  /* Com mouse, reler as anteriores aparece na linha apontada. A primeira pessoa já mostra. */
  @media (hover: hover) {
    li:not(:first-child) .antes {
      opacity: 0;
      transition: opacity 140ms;
    }
    li:hover .antes,
    li .antes:focus-visible {
      opacity: 1;
    }
  }
  @media (max-width: 560px) {
    header {
      padding-left: 16px;
    }
    h2 small {
      display: block;
      margin: 0;
    }
    .mais {
      padding: 0 16px;
    }
    li {
      padding-inline: 6px 12px;
      gap: 10px;
    }
    .antes {
      display: none;
    }
    .primeira {
      flex-wrap: wrap;
    }
    .primeira .cresce {
      flex-basis: 50%;
    }
    .primeira .tinta {
      width: 100%;
    }
  }
  /* Celular estreito: a linha de baixo usa a largura toda, em vez de virar uma coluna de uma palavra. */
  @media (max-width: 380px) {
    li:not(.primeira) {
      display: grid;
      grid-template-columns: auto 1fr auto;
      gap: 0 10px;
    }
    li:not(.primeira) > :global(.rosto) {
      display: none;
    }
    li:not(.primeira) .cresce {
      display: contents;
    }
    li:not(.primeira) b {
      grid-area: 1 / 2;
      min-width: 0;
    }
    li:not(.primeira) small {
      grid-column: 2 / -1;
    }
    li:not(.primeira) .bt {
      grid-area: 1 / 3;
    }
  }
</style>
