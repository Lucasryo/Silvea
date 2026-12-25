<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte';
  import { rota } from '../nucleo/rota.svelte';
  import { sessao } from '../nucleo/sessao.svelte';
  import { duracao } from '../nucleo/tempo';
  import { primeiro } from '../nucleo/texto';
  import Gota from '../pecas/Gota.svelte';
  import Icone from '../pecas/Icone.svelte';
  import { origemDe, type Origem } from '../pecas/lugar';
  import { video } from './equipe.svelte';
  import Fluxo from './Fluxo.svelte';
  import { mostrar } from './mostrar.svelte';
  import { dentro } from './quadro';
  import type { VideoDaConsulta } from './tipos';

  /**
   * O paciente, na tela de quem atende. Fica no lugar dele ao lado do texto; saiu da vista ou foi arrastado, anda solto
   * por um canto; grande, ocupa o meio e o texto continua do lado. É sempre a mesma peça, que muda de forma.
   */
  const { fora = false, d = null }: { fora?: boolean; d?: VideoDaConsulta | null } = $props();
  const l = $derived(video.lig!);
  const nome = $derived(primeiro(video.de?.nome ?? ''));
  let posto = $state<HTMLDivElement>();
  let caixa = $state<HTMLElement>();
  let tela = $state<HTMLDivElement>();
  let aVista = $state(true);
  let largo = $state(innerWidth > 1180);
  let pop = $state.raw<{ q: 'mostrar' | 'ajustes'; de: Origem } | null>(null);
  const solto = $derived(fora || video.solto || (!aVista && !video.grande));
  const forma = $derived(video.grande ? (fora || !largo ? 'cheio' : 'meio') : solto ? 'solto' : 'posto');

  $effect(() => {
    if (fora) return;
    untrack(() => video.postos++);
    return () => void untrack(() => video.postos--);
  });
  // Rolou a folha para baixo: o rosto acompanha, em vez de ficar lá em cima.
  $effect(() => {
    if (!posto || fora) return;
    const o = new IntersectionObserver((e) => (aVista = (e.at(-1)?.intersectionRatio ?? 1) > 0.35), { threshold: [0, 0.35, 0.6], rootMargin: '-60px 0px 0px' });
    o.observe(posto);
    return () => o.disconnect();
  });
  // Muda de forma a partir de onde estava, na curva da casa.
  let antes: DOMRect | null = null;
  $effect.pre(() => {
    void forma;
    void video.canto;
    antes = caixa?.getBoundingClientRect() ?? null;
  });
  $effect(() => {
    void forma;
    void video.canto;
    const a = antes;
    if (!a?.width || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    void tick().then(() => {
      const b = caixa?.getBoundingClientRect();
      if (!b?.width || (Math.abs(a.x - b.x) < 2 && Math.abs(a.width - b.width) < 2 && Math.abs(a.y - b.y) < 2)) return;
      caixa!.animate([{ transformOrigin: '0 0', transform: `translate(${a.x - b.x}px, ${a.y - b.y}px) scale(${a.width / b.width}, ${a.height / b.height})` }, { transformOrigin: '0 0', transform: 'none' }], { duration: 320, easing: 'cubic-bezier(.22,1,.36,1)' });
    });
  });
  $effect(() => {
    if (l.chegou) void untrack(() => video.comecou());
  });
  // A sala acabou por outro caminho: o atendimento foi encerrado, ou o vídeo abriu noutra janela.
  $effect(() => {
    if (l.estado === 'acabou') untrack(() => { mostrar.para(false); video.larga(); });
  });
  $effect(() => {
    if (tela && mostrar.quadro) {
      const c = mostrar.quadro.tela;
      tela.append(c);
      return () => c.remove();
    }
  });
  onDestroy(() => clearTimeout(tt));

  const minutos = $derived(l.sala.comecou_em ? Math.max(0, Math.floor((sessao.agora - Date.parse(l.sala.comecou_em)) / 60_000)) : 0);
  const diz = $derived(
    l.estado === 'outro' ? 'O vídeo abriu em outra janela'
    : l.estado === 'sem_caminho' ? 'A rede não deixou os aparelhos se acharem'
    : l.estado === 'voltando' ? 'A conexão caiu. Voltando'
    : l.estado === 'ligando' ? 'Ligando'
    : l.estado === 'esperando' ? (l.sala.comecou_em ? `${nome} saiu da sala` : `${nome} ainda não entrou`)
    : '',
  );
  /** Por que não há rosto, mesmo ligada. */
  const semRosto = $derived(l.estado !== 'ligada' ? '' : l.outro.rede ? 'Rede fraca do outro lado. Só a voz' : !l.outro.camera ? `${nome} está sem câmera` : '');
  const minha = $derived(l.soVoz ? 'Só a sua voz está indo' : l.degrau === 3 ? 'Sua rede está fraca. Só a sua voz está indo' : l.semServidor ? 'Sem servidor. A conversa continua direto' : '');

  // Arrastar: solta de onde está e cai no canto para onde foi jogado.
  let mao = $state.raw<{ x: number; y: number; dx: number; dy: number; vx: number; vy: number; t: number } | null>(null);
  function pega(e: PointerEvent): void {
    if (e.button || forma === 'cheio' || forma === 'meio' || (e.target as Element).closest('button, canvas, input')) return;
    mao = { x: e.clientX, y: e.clientY, dx: 0, dy: 0, vx: 0, vy: 0, t: e.timeStamp };
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
  }
  function leva(e: PointerEvent): void {
    if (!mao) return;
    const dx = e.clientX - mao.x, dy = e.clientY - mao.y, dt = Math.max(1, e.timeStamp - mao.t);
    mao = { ...mao, dx, dy, vx: (dx - mao.dx) / dt, vy: (dy - mao.dy) / dt, t: e.timeStamp };
  }
  function larga(e: PointerEvent): void {
    const m = mao;
    mao = null;
    if (!m || Math.hypot(m.dx, m.dy) < 12) return;
    const x = e.clientX + m.vx * 180, y = e.clientY + m.vy * 180;
    video.canto = (y > innerHeight / 2 ? 2 : 0) + (x > innerWidth / 2 ? 1 : 0);
    video.solto = true;
  }
  function tecla(e: KeyboardEvent): void {
    const c = video.canto;
    const novo = { ArrowLeft: c & 2, ArrowRight: c | 1, ArrowUp: c & 1, ArrowDown: c | 2 }[e.key];
    if (novo === undefined || forma !== 'solto') return;
    e.preventDefault();
    video.canto = novo;
  }

  // Apontar na imagem que se mostra, aproximar e arrastar.
  let puxa: { x: number; y: number } | null = null;
  function naImagem(e: PointerEvent): void {
    const q = mostrar.quadro!;
    const r = tela!.getBoundingClientRect();
    if (puxa && e.buttons) {
      const p = Math.min(r.width / q.tela.width, r.height / q.tela.height);
      q.arrasta((e.clientX - puxa.x) / (q.tela.width * p), (e.clientY - puxa.y) / (q.tela.height * p));
      puxa = { x: e.clientX, y: e.clientY };
      return;
    }
    const p = dentro(e.clientX - r.x, e.clientY - r.y, r, q.tela.width, q.tela.height);
    if (p) mostrar.ponteiro(p.x, p.y);
  }
  let tt: ReturnType<typeof setTimeout> | undefined;
  let quer = $state(false);
  /** Encerrar pede um segundo toque no mesmo lugar: volta, mas interrompe alguém no meio de uma frase. */
  function encerra(): void {
    if (quer) {
      quer = false;
      mostrar.para(false);
      return void video.encerra();
    }
    quer = true;
    clearTimeout(tt);
    tt = setTimeout(() => (quer = false), 4000);
  }
</script>

<svelte:window onresize={() => (largo = innerWidth > 1180)} onkeydown={(e) => e.key === 'Escape' && forma === 'cheio' && !document.querySelector('dialog[open]') && (video.grande = false)} />
<div class={['posto', forma]} bind:this={posto}>
  <section
    bind:this={caixa}
    class={['v', forma, `c${video.canto}`, { pegando: mao }]}
    aria-label="Vídeo com {nome}"
    style:transform={mao ? `translate(${mao.dx}px, ${mao.dy}px)` : null}
  >
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class={['palco sempre-claro', { mostra: mostrar.quadro }]} role="group" aria-label={forma === 'solto' ? 'Vídeo solto. As setas mudam de canto' : 'Vídeo'} tabindex={forma === 'solto' ? 0 : undefined} onpointerdown={pega} onpointermove={leva} onpointerup={larga} onpointercancel={() => (mao = null)} onkeydown={tecla} ondblclick={(e) => !(e.target as Element).closest('button, canvas') && (video.grande = !video.grande)}>
      {#if mostrar.quadro}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div class="imagem" bind:this={tela} onpointermove={naImagem} onpointerdown={(e) => mostrar.quadro!.perto > 1 && ((puxa = { x: e.clientX, y: e.clientY }), e.currentTarget.setPointerCapture(e.pointerId))} onpointerup={() => (puxa = null)} onwheel={(e) => { e.preventDefault(); const r = e.currentTarget.getBoundingClientRect(); mostrar.quadro!.aproxima(e.deltaY < 0 ? 1.15 : 1 / 1.15, (e.clientX - r.x) / r.width, (e.clientY - r.y) / r.height); }}></div>
        <div class="lentes"><button class="bt so" aria-label="Afastar a imagem" onclick={() => mostrar.quadro!.aproxima(1 / 1.5)}><Icone nome="menos" /></button><button class="bt so" aria-label="Aproximar a imagem" onclick={() => mostrar.quadro!.aproxima(1.5)}><Icone nome="mais" /></button></div>
      {/if}
      <div class={['dele', { apagado: diz || semRosto }]}><Fluxo fluxo={l.dele} rotulo="Imagem de {nome}" /></div>
      {#if diz || semRosto}
        <div class="sem surge" role="status">
          {#if l.estado === 'ligando' || l.estado === 'voltando' || l.estado === 'esperando'}<Gota t={30} />{/if}
          <p>{diz || semRosto}.</p>
          {#if l.estado === 'sem_caminho'}<small>{d?.rele === false ? 'Este servidor só liga aparelhos que se alcançam direto. Peça para trocar entre o wifi e a internet do celular, ou siga pelo telefone.' : 'Peça para trocar entre o wifi e a internet do celular, ou siga pelo telefone.'}{#if d?.telefone}{' '}<b>{d.telefone}</b>{/if}</small>
          {:else if l.estado === 'outro'}<button class="bt" onclick={() => { const c = video.de!; video.larga(); void video.abre(c); }}>Trazer para cá</button>
          {:else if l.estado === 'esperando' && !l.sala.comecou_em}<small>Assim que entrar, aparece aqui.</small>{/if}
        </div>
      {/if}
      {#if l.estado === 'ligada' && l.sala.comecou_em}<p class="ha"><i></i>{minutos ? duracao(minutos) : 'agora'}</p>{/if}
      {#if l.meu && l.camera}<div class="eu"><Fluxo fluxo={l.meu} mudo espelho rotulo="A sua imagem" /></div>{/if}
      <div class="alto">
        {#if forma === 'solto' && !fora}<button class="bt" onclick={() => { video.solto = false; if (!aVista) posto?.scrollIntoView({ block: 'center', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }); }}>Prender</button>{/if}
        {#if fora}<button class="bt" onclick={() => rota.vai(`/atendimento/${video.de!.id}`)}>Voltar à consulta</button>{/if}
        <button class="bt so" aria-label={video.grande ? 'Diminuir o vídeo' : 'Aumentar o vídeo'} onclick={() => (video.grande = !video.grande)}><Icone nome={video.grande ? 'menos' : 'amplia'} /></button>
      </div>
      {#if l.mostrando}<p class="mostra sobe"><span class="corta">{nome} vê: {l.mostrando}</span><button class="bt" onclick={() => mostrar.para()}>Parar</button></p>
      {:else if video.foto}<p class="mostra sobe" role="status"><span>{video.foto.fase === 'pedida' ? `Esperando ${nome} tirar e autorizar a foto` : video.foto.fase === 'vindo' ? 'A foto está chegando' : 'A foto está nos arquivos da ficha'}</span></p>
      {:else if video.pediuAponta}<p class="mostra sobe" role="status"><span>{nome} está com o corpo na tela para apontar</span><button class="bt" onclick={() => video.aponta(false)}>Fechar</button></p>{/if}
    </div>
    <div class="mandos" role="toolbar" aria-label="Vídeo">
      <button class="bt solto" aria-pressed={!l.som} onclick={() => l.poeSom(!l.som)}>{l.som ? 'Mudo' : 'Falar'}</button>
      <button class="bt solto" aria-pressed={!l.camera} disabled={!l.meu?.getVideoTracks().length} onclick={() => void l.poeCamera(!l.camera)}>{l.camera ? 'Sem câmera' : 'Com câmera'}</button>
      <button class="bt solto" disabled={l.estado !== 'ligada'} onclick={(e) => (pop = { q: 'mostrar', de: origemDe(e) })}>Mostrar</button>
      <button class="bt solto" onclick={(e) => (pop = { q: 'ajustes', de: origemDe(e) })}>Mais</button>
      <button class={['bt solto fim', { quer }]} onclick={encerra}>{quer ? 'Encerrar?' : 'Encerrar'}</button>
    </div>
    {#if minha && l.estado !== 'outro'}<p class="minha" role="status">{minha}.{#if l.soVoz}<button class="bt link" onclick={() => void l.poeSoVoz(false)}>Voltar a imagem</button>{/if}</p>{/if}
  </section>
</div>

{#if pop?.q === 'mostrar'}{const de = $derived(pop.de)}{#await import('./PopMostrar.svelte') then { default: PopMostrar }}<PopMostrar {de} onfecha={() => (pop = null)} />{/await}
{:else if pop?.q === 'ajustes'}{const de = $derived(pop.de)}{#await import('./PopAparelhos.svelte') then { default: PopAparelhos }}<PopAparelhos {de} onfecha={() => (pop = null)} />{/await}{/if}

<style>
  .posto {
    min-width: 0;
  }
  /* O lugar dele continua guardado enquanto anda solto: o que está embaixo não pula. */
  .posto.solto,
  .posto.cheio {
    aspect-ratio: 4 / 3;
    border: 1px dashed var(--linha-forte);
    border-radius: var(--r-g);
  }
  .v {
    display: grid;
    grid-template: minmax(0, 1fr) auto auto / minmax(0, 1fr);
    gap: 4px;
    min-width: 0;
  }
  .palco {
    position: relative;
    aspect-ratio: 4 / 3;
    overflow: hidden;
    border-radius: 11px;
    background: #202124;
    color: #fff;
    touch-action: pan-y;
  }
  .palco:focus-visible {
    outline-offset: 3px;
  }
  .dele,
  .imagem {
    position: absolute;
    inset: 0;
    transition: opacity 280ms;
  }
  .dele.apagado {
    opacity: 0;
  }
  .imagem :global(canvas) {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
    cursor: crosshair;
    touch-action: none;
  }
  /* Mostrando uma imagem, ela fica com o palco e o rosto vai para o canto. */
  .mostra .dele {
    inset: 10px auto auto 10px;
    width: 26%;
    aspect-ratio: 4 / 3;
    border-radius: var(--r);
    overflow: hidden;
    z-index: 1;
  }
  .lentes {
    position: absolute;
    left: 10px;
    bottom: 10px;
    z-index: 2;
    display: flex;
    gap: 6px;
  }
  .sem {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 10px;
    padding: 20px 28px;
    text-align: center;
    pointer-events: none;
  }
  .sem .bt {
    pointer-events: auto;
    color: var(--tinta);
  }
  .sem p {
    font-size: 15px;
    font-weight: 600;
  }
  .sem small {
    max-width: 300px;
    font-size: 13px;
    line-height: 1.5;
    color: #d6d7d9;
  }
  .eu {
    position: absolute;
    right: 10px;
    bottom: 10px;
    width: 22%;
    min-width: 62px;
    max-width: 168px;
    aspect-ratio: 4 / 3;
    border-radius: 8px;
    overflow: hidden;
    background: #303236;
    box-shadow: 0 0 0 1.5px rgb(255 255 255 / 0.5);
  }
  .ha,
  .mostra {
    position: absolute;
    display: flex;
    align-items: center;
    border-radius: 7px;
    background: rgb(20 20 22 / 0.78);
    font-size: 12.5px;
    font-weight: 600;
  }
  .ha {
    left: 10px;
    top: 10px;
    gap: 7px;
    height: 26px;
    padding: 0 9px;
  }
  .ha i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ambar);
  }
  .palco.mostra .ha {
    top: auto;
    bottom: 12px;
    left: 92px;
  }
  .palco > .mostra {
    left: 10px;
    right: 10px;
    bottom: 10px;
    z-index: 2;
    justify-content: space-between;
    gap: 10px;
    min-height: 34px;
    padding: 6px 6px 6px 12px;
    animation: sobe 320ms var(--curva);
  }
  .palco:has(> .mostra) .eu,
  .palco:has(> .mostra) .lentes,
  .palco:has(> .mostra) .ha {
    bottom: 58px;
  }
  .palco:has(> .mostra):not(.mostra) .ha {
    bottom: auto;
  }
  .alto {
    position: absolute;
    right: 10px;
    top: 10px;
    z-index: 3;
    display: flex;
    gap: 6px;
  }
  .palco .bt {
    border-color: transparent;
    color: var(--tinta);
  }
  .mandos {
    display: flex;
    justify-content: space-between;
    gap: 2px;
  }
  .mandos .bt {
    min-width: var(--alvo);
    padding-inline: 6px;
    white-space: nowrap;
  }
  /* No bolso pequeno não cabem os cinco numa linha: Encerrar desce, em vez de um entrar no outro. */
  @media (max-width: 360px) {
    .mandos {
      flex-wrap: wrap;
    }
  }
  .mandos .bt[aria-pressed='true'] {
    background: var(--atencao-suave);
    color: var(--atencao);
  }
  .fim {
    color: var(--critico);
  }
  .fim.quer {
    background: var(--critico-suave);
  }
  .minha {
    display: flex;
    align-items: center;
    padding: 4px 9px;
    color: var(--atencao);
    font-size: 13px;
  }
  /* Solto: um canto da janela, com os comandos por cima quando a mão chega. */
  .v.solto {
    position: fixed;
    z-index: 30;
    width: clamp(292px, 23vw, 336px);
    padding: 6px;
    border: 1px solid var(--linha);
    border-radius: 16px;
    background: var(--papel);
    box-shadow: var(--sombra-alta);
  }
  .v.solto .palco {
    cursor: grab;
    touch-action: none;
  }
  .pegando,
  .pegando .palco {
    cursor: grabbing;
    user-select: none;
  }
  .c0,
  .c1 {
    top: 72px;
  }
  .c2,
  .c3 {
    bottom: calc(76px + var(--menu));
  }
  .c0,
  .c2 {
    left: 236px;
  }
  .c1,
  .c3 {
    right: 16px;
  }
  .v.solto .mandos .bt {
    padding-inline: 6px;
    font-size: 13px;
  }
  .v.meio .palco {
    aspect-ratio: auto;
    height: calc(100dvh - 330px);
    min-height: 420px;
  }
  .v.cheio {
    position: fixed;
    inset: 0 0 var(--menu);
    z-index: 35;
    padding: 10px;
    background: var(--papel);
  }
  .v.cheio .palco {
    aspect-ratio: auto;
  }
  .v.cheio .mandos {
    justify-content: center;
    gap: 8px;
  }
  @media (max-width: 900px) {
    .c0,
    .c2 {
      left: 10px;
    }
    .c1,
    .c3 {
      right: 10px;
    }
    .v.solto {
      width: min(236px, 62vw);
    }
    /* No bolso, solto é só o rosto: os comandos estão a um toque, no grande. */
    .v.solto .mandos,
    .v.solto .ha,
    .v.solto .eu {
      display: none;
    }
    .v.cheio .mandos {
      gap: 0;
      justify-content: space-between;
    }
    .mandos .bt {
      padding-inline: 5px;
      font-size: 13px;
    }
  }
</style>
