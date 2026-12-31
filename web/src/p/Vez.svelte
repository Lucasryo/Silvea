<script lang="ts">
  import { onMount } from 'svelte';
  import { SISTEMAS } from '../areas/sistemas';
  import { recado } from '../nucleo/api';
  import type { VideoDoLink } from '../video/tipos';
  import { alta, diaFalado, horaDe, partes } from '../nucleo/tempo';
  import type { Clinica } from '../nucleo/tipos';
  import Guarda from './Guarda.svelte';
  import PagaVez from './PagaVez.svelte';
  import { chama, insiste } from './porta';
  import { quem } from './respostas';
  import { tela } from './tela.svelte';
  import type { Vez } from './tipos';

  /** Chegar, esperar e ser chamado. Dos outros, só quantos são. */
  const { clinica, paciente, chamar = '', minutos = 2, telefone, inicial, onadianta, onrevisa, onmuda }: { clinica: Clinica; paciente: string; /** Como quem lê pediu para ser chamado. */ chamar?: string; /** Quanto leva a conversa. */ minutos?: number; telefone?: string | null | undefined; inicial: Vez; onadianta?: (() => void) | undefined; onrevisa?: (() => void) | undefined; onmuda?: (v: Vez) => void } = $props();
  // svelte-ignore state_referenced_locally
  let v = $state.raw(inicial);
  const ato = $derived(SISTEMAS[v.area].ato);
  /** Quem lê é o tutor, e a vez é do animal. */
  const animal = $derived(v.area === 'veterinaria' ? paciente : '');
  const nome = $derived(chamar || (animal ? (v.tutor ?? '') : paciente));
  const ei = $derived(nome && `, ${nome}`);
  /** Quem trabalha sozinha não tem recepção: o aviso cai direto para ela. */
  const avisa = $derived(v.jeito === 'sozinho' ? quem(v.profissional) : 'a recepção');
  let indo = $state(false);
  let erro = $state('');
  // svelte-ignore state_referenced_locally
  let hoje = $state(partes(Date.now(), clinica.fuso).dia);
  const tempo = (m: number): string => (m < 60 ? `${m} minutos` : `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ''}`);
  const h = (q: string): string => horaDe(q, clinica.fuso);
  const dia = $derived(partes(v.inicio, clinica.fuso).dia);
  const dentro = $derived(v.situacao === 'chegou' || v.situacao === 'atendimento');
  const vez = $derived(v.situacao === 'atendimento' || (v.situacao === 'chegou' && Boolean(v.chamado)));
  /** Quem está na frente. A água sobe um tanto a cada pessoa que entra. */
  const frente = $derived(Math.max(0, (v.posicao ?? 1) - 1));
  $effect(() => tela.agua(noVideo ? 0.27 : vez ? 1.06 : v.situacao === 'chegou' ? Math.max(0.22, 0.56 - frente * 0.08) : v.situacao === 'confirmado' ? 0.4 : v.situacao === 'cancelado' ? 0.08 : 0.27));
  async function busca(): Promise<void> {
    const antes = vez;
    v = { ...v, ...(await chama<Vez>('POST', '/chegada')) };
    if (vez && !antes) navigator.vibrate?.([80, 60, 160]);
    onmuda?.(v);
  }
  async function chega(): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      await insiste(busca, (e) => (tela.semRede = e));
      navigator.vibrate?.(30);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  /** O que o vídeo deste horário deixa fazer. Sem o módulo, ou num horário na clínica, a tela é a de sempre. */
  let video = $state.raw<VideoDoLink | null>(null);
  let noVideo = $state(false);
  const olhaVideo = (): Promise<void> => chama<VideoDoLink>('POST', '/video', {}, { tentativas: 1 }).then((x) => void (video = x.ligado ? x : null), () => {});
  const situacao = $derived(v.situacao);
  /** Quem atende pode abrir o vídeo num horário que era na clínica: em atendimento, a pessoa fica sabendo aqui. */
  const cabeVideo = $derived((v.por_video && dia === hoje) || situacao === 'atendimento');
  // Ao abrir e a cada passo do horário. No meio, quem pergunta é o relógio lá embaixo, uma vez por volta.
  $effect(() => {
    void situacao;
    if (cabeVideo) void olhaVideo();
  });
  const podeEntrar = $derived(video?.janela === 'aberta' && !video.sala?.encerrado_em);
  const some = (_: Element): { duration: number; easing: (t: number) => number; css: (t: number) => string } => ({ duration: matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 600, easing: (t) => 1 - (1 - t) ** 4, css: (t) => `opacity:${t};width:${t * 16}px;margin-right:${(t - 1) * 8}px` });
  /** Avisar o atraso muda de ideia fácil: outro toque troca os minutos, e "chego na hora" tira o aviso. */
  let escolhe = $state(false);
  async function atrasa(minutos: number): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      v = { ...v, ...(await insiste(() => chama<Vez>('POST', '/atraso', { minutos }), (e) => (tela.semRede = e))) };
      escolhe = false;
      navigator.vibrate?.(30);
      onmuda?.(v);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  /** Antes da hora: vem, não vem ou prefere outro dia. Dá para trocar a resposta enquanto o horário estiver livre. */
  let sai = $state(false);
  async function presenca(resposta: 'vou' | 'nao_vou' | 'outro_dia'): Promise<void> {
    if (indo) return;
    indo = true;
    erro = '';
    try {
      v = { ...v, ...(await insiste(() => chama<Vez>('POST', '/presenca', { resposta }), (e) => (tela.semRede = e))) };
      sai = false;
      navigator.vibrate?.(30);
      onmuda?.(v);
    } catch (e) {
      erro = recado(e);
    }
    indo = false;
  }
  onMount(() => {
    // Quem já chegou pergunta de novo a cada meio minuto, e mais perto disso quando é o próximo. Só com a tela à vista.
    let t: ReturnType<typeof setTimeout>;
    const olha = (abriu = false): void => {
      clearTimeout(t);
      hoje = partes(Date.now(), clinica.fuso).dia;
      t = setTimeout(olha, (v.posicao ?? 9) <= 1 ? 8_000 + Math.random() * 3_000 : 25_000 + Math.random() * 10_000);
      if (!abriu && !noVideo && cabeVideo && !document.hidden) void olhaVideo();
      if (dentro && !document.hidden) void busca().then(() => (tela.semRede = false), () => {});
    };
    olha(true);
    const volta = (): void => void (!document.hidden && olha());
    document.addEventListener('visibilitychange', volta);
    return () => {
      clearTimeout(t);
      document.removeEventListener('visibilitychange', volta);
    };
  });
</script>

{#if noVideo && video}
  {#await import('./Video.svelte')}<div class="corpo" role="status"><p class="apoio">Abrindo</p></div>{:then m}<m.default {clinica} d={video} vez={v} {frente} telefone={telefone ?? null} onentra={async () => { if (!dentro) await insiste(busca, (e) => (tela.semRede = e)); }} onsai={() => { noVideo = false; void olhaVideo(); }} />{:catch}<div class="corpo"><h1>A internet caiu no meio.</h1><button class="bt tinta" onclick={() => location.reload()}>Tentar de novo</button></div>{/await}
{:else}{#snippet pagar()}{#if v.a_pagar}<PagaVez a={v.a_pagar} {ato} clinica={clinica.nome} forte={v.situacao === 'finalizado'} />{/if}{/snippet}{#key v.situacao}
  <div class="corpo" aria-live="polite">
    {#if vez}
      <div class="sobe">{#if animal}<h1 class="grande">É a vez de {animal}.</h1>{:else}<p class="diz">{nome},</p><h1 class="grande">é a sua vez.</h1>{/if}{#if v.chamado?.sala}<p class="sala">{v.chamado.sala}</p>{/if}<p class="diz">{alta(quem(v.profissional))} espera {animal ? 'vocês' : 'você'}{podeEntrar ? ' no vídeo' : ''}.</p></div>
      {#if podeEntrar}<div class="chao"><button class="bt todo" onclick={() => (noVideo = true)}>Entrar no vídeo</button></div>{/if}
    {:else if v.situacao === 'chegou'}
      <div class="sobe">
        <p class="diz">{v.por_video ? 'Tudo pronto' : 'Que bom que você chegou'}{ei}.</p>
        <h1 class="grande">{#if (v.posicao ?? 1) <= 1}A próxima vez é sua.{:else if v.posicao === 2}Tem uma pessoa na sua frente.{:else}Tem {v.posicao! - 1} pessoas na sua frente.{/if}</h1>
        {#if frente}<p class="fila" aria-hidden="true">{#each { length: Math.min(frente, 8) }, i (i)}<i out:some></i>{/each}<b>você</b></p>{/if}
        <p class="diz">{#if v.previsao}Devemos chamar perto das <b>{h(v.previsao)}</b>.{' '}{/if}Seu horário é às {h(v.inicio)}, com {quem(v.profissional)}.</p>
      </div>
      {#if podeEntrar}<button class="bt tinta todo sobe" style:--i={2} onclick={() => (noVideo = true)}>Entrar na sala de vídeo</button>{/if}
      {@render pagar()}
      <div class="depois sobe" style:--i={3}>
        {#if onadianta}<h2>Enquanto isso</h2><button class="passo" onclick={onadianta}><span class="cresce"><b>Adiantar a conversa</b><span class="apoio">Conte como {animal || 'você'} está, em {minutos} minutos</span></span></button>
        {:else if onrevisa}<button class="passo" onclick={onrevisa}><span class="cresce"><b>Ver minhas respostas</b></span></button>{/if}
        <p class="apoio">Pode deixar esta tela aberta: ela avisa quando for a sua vez. Precisa de ajuda? Fale com {avisa}.</p>
      </div>
    {:else if v.situacao === 'finalizado'}
      <div class="sobe"><h1>{alta(ato)} feita{ei}.</h1><p class="diz">{v.por_video ? 'Obrigado pela conversa' : 'Obrigado por vir'}. Ficou alguma dúvida? Fale com a {clinica.nome}.</p></div>
      {@render pagar()}
    {:else if v.situacao === 'cancelado'}
      <div class="sobe">
        <h1 class="grande">{v.pode_voltar ? 'Tudo bem, desmarcamos.' : 'Este horário foi desmarcado.'}</h1>
        <p class="diz">{#if v.quer_outro}A {clinica.nome} já sabe que você quer outro dia, e chama você para combinar.{:else if v.pode_voltar}Obrigado por avisar{ei}. Outra pessoa pode usar este horário.{:else}Fale com a {clinica.nome} para marcar outro.{/if}</p>
      </div>
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      {#if v.pode_voltar}<div class="chao"><button class="bt todo" disabled={indo} onclick={() => presenca('vou')}>Mudei de ideia, eu vou</button><p class="apoio">Era {diaFalado(dia, hoje)}, às {h(v.inicio)}. Vale enquanto ninguém ficar com ele.</p></div>{/if}
    {:else}
      <div class="sobe">
        <p class="diz">Oi{ei}. {animal ? (v.por_video ? `A consulta de ${animal} é` : `${animal} vem`) : 'É'} {diaFalado(dia, hoje)},</p>
        <h1 class="grande">{h(v.inicio)}</h1>
        <p class="diz">{v.tipo} com {quem(v.profissional)}. Reserve {tempo(v.duracao_min)}.</p>
        {#if v.por_video}<p class="preparo sobe" style:--i={1}><b>É por vídeo</b>Você não precisa ir até a clínica. Separe um lugar calmo e o celular carregado.</p>{/if}
        {#if v.preparo}<p class="preparo sobe" style:--i={1}><b>Para esse dia</b>{v.preparo}</p>{/if}
        {#if v.situacao === 'confirmado' && dia !== hoje}<p class="tarde sobe" role="status"><span><b>Presença confirmada.</b> Esperamos você.</span></p>{/if}
        {#if v.casa_atrasada_min && !v.atraso_min}<p class="tarde sobe"><span>Hoje a agenda corre uns <b>{v.casa_atrasada_min} minutos atrasada</b>. {v.por_video ? 'Fique com calma' : 'Pode vir com calma'}: avisamos aqui a sua vez.</span></p>{/if}
        {#if v.atraso_min}<p class="tarde sobe" role="status"><span>{alta(avisa)} já sabe: você chega perto das <b>{h(new Date(Date.parse(v.inicio) + v.atraso_min * 60_000).toISOString())}</b>.</span></p>{/if}
      </div>
      {#if !sai}{@render pagar()}{/if}
      {#if erro}<p class="erro" role="alert">{erro}</p>{/if}
      <div class="chao">
        {#if sai}
          <div class="sobe quanto" role="group" aria-labelledby="t-sai"><h2 id="t-sai">O que é melhor para você?</h2>
            <button class="bt todo" disabled={indo} onclick={() => presenca('outro_dia')}>Quero outro dia</button>
            <button class="bt todo" disabled={indo} onclick={() => presenca('nao_vou')}>Só desmarcar</button>
            <button class="bt link" onclick={() => (sai = false)}>Deixar como está</button></div>
        {:else}
          {#if dia === hoje && podeEntrar}<button class="bt tinta todo" onclick={() => (noVideo = true)}>Preparar a câmera</button><p class="apoio">Leva um minuto. Depois é só esperar a sua vez.</p>
          {:else if dia === hoje && video?.janela === 'cedo' && video.abre_em}<p class="tarde"><span>A sala de vídeo abre às <b>{h(video.abre_em)}</b>. Esta tela avisa.</span></p>
          {:else if dia === hoje}<button class="bt tinta todo" disabled={indo} onclick={chega}>{indo ? 'Avisando' : v.por_video ? 'Estou aqui' : 'Cheguei'}</button><p class="apoio">{v.por_video ? 'Toque quando puder começar' : 'Toque quando estiver na clínica'}. {alta(avisa)} fica sabendo na hora.</p>
            {#if escolhe}
              <div class="sobe quanto" role="group" aria-labelledby="t-quanto"><h2 id="t-quanto">Quanto você atrasa?</h2>
                <div class="linha">{#each [10, 20, 30, 45] as m (m)}<button class="bt cresce" aria-pressed={v.atraso_min === m} disabled={indo} onclick={() => atrasa(m)}>{m} min</button>{/each}</div></div>
            {:else}<div class="linha dois"><button class="bt link" onclick={() => (escolhe = true)}>{v.atraso_min ? 'Mudar o atraso' : 'Vou me atrasar'}</button>{#if v.atraso_min}<button class="bt link" disabled={indo} onclick={() => atrasa(0)}>Chego na hora</button>{/if}</div>{/if}
          {:else}
            {#if v.situacao === 'marcado'}<button class="bt tinta todo" disabled={indo} onclick={() => presenca('vou')}>{indo ? 'Avisando' : 'Vou sim'}</button>
            {:else}<Guarda id="{v.inicio}-{clinica.slug}" inicio={v.inicio} titulo="{v.tipo} na {clinica.nome}" min={v.duracao_min} nota={[`Com ${v.profissional}.`, v.preparo, v.por_video ? 'É por vídeo. Abra o link da clínica na hora.' : 'Abra o link da clínica quando chegar.'].filter(Boolean).join(' ')} /><p class="apoio">No dia, abra este mesmo endereço na clínica e avise que chegou.</p>{/if}{/if}
          {#if Date.parse(v.inicio) > Date.now()}<button class="bt link" onclick={() => (sai = true)}>{v.por_video ? 'Não vou conseguir' : 'Não vou conseguir ir'}</button>{/if}
          {#if onadianta}<button class="bt todo" onclick={onadianta}>Adiantar a conversa</button>
          {:else if onrevisa}<button class="bt link" onclick={onrevisa}>Ver minhas respostas</button>{/if}
        {/if}
      </div>
    {/if}
  </div>
{/key}{/if}

<style>
  .corpo {
    padding-top: 52px;
  }
  b {
    font-weight: 600;
  }
  .fila {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 1.1em;
  }
  .fila i {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--cor) 30%, white);
  }
  .fila b {
    padding: 4px 12px;
    border-radius: var(--r);
    background: var(--cor);
    color: var(--sobre-cor);
    font-size: 0.88em;
  }
  .sala {
    margin: 14px 0 10px;
    font-size: 1.8em;
    font-weight: 650;
    letter-spacing: -0.03em;
  }
  .tarde {
    display: flex;
    gap: 8px;
    margin-top: 16px;
    padding: 12px 14px;
    border-radius: var(--r);
    background: var(--suave);
  }
  .preparo {
    margin-top: 16px;
    padding: 14px 18px;
    border: 1px solid var(--linha-forte);
    border-radius: var(--r-g);
    background: #fff;
  }
  .preparo b {
    display: block;
  }
  .quanto {
    display: grid;
    gap: 10px;
  }
  .quanto .bt {
    padding-inline: 0;
  }
  .dois {
    justify-content: center;
  }
  .dois .bt {
    white-space: nowrap;
  }
  /* Celular pequeno: os minutos em duas fileiras, com folga para o dedo. */
  @media (max-width: 350px) {
    .quanto .linha {
      display: grid;
      grid-template-columns: 1fr 1fr;
    }
    .dois {
      gap: 0;
    }
    .dois .bt {
      padding-inline: 10px;
    }
  }
  .depois {
    display: grid;
    gap: 14px;
    margin-top: 44px;
  }
  .passo {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: 52px;
    padding: 10px 0;
    border-block: 1px solid color-mix(in srgb, var(--cor) 25%, transparent);
  }
  .passo span,
  .passo b {
    display: block;
  }
</style>
