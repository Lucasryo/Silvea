<script module lang="ts">
  import { semDuplo } from './duplo';
  semDuplo();
</script>

<script lang="ts">
  import { getContext, onMount, setContext, tick, type Snippet } from 'svelte';
  import type { Capa } from './capas/capas';
  import Icone from './Icone.svelte';
  import { aoLado, type Origem } from './lugar';

  /**
   * Pop-out que nasce da gota no ponto tocado. `lado` fica junto do que foi tocado, `centro` no meio,
   * `gaveta` encosta na direita. No celular os três viram folha que sobe do pé da tela.
   * Usa o `<dialog>` do navegador: foco preso, Esc e volta do foco já vêm dele.
   */
  interface Props {
    titulo: string;
    sub?: string;
    de?: Origem | undefined;
    tipo?: 'lado' | 'centro' | 'gaveta';
    largura?: number;
    /** Esconde o título de quem vê, mas não do leitor de tela. */
    limpo?: boolean;
    /** A foto e a miniatura do alto, em começo, conclusão e explicação. Quais existem está em `capas/capas.ts`. */
    capa?: Capa | undefined;
    onfecha: () => void;
    children: Snippet<[() => void]>;
    pe?: Snippet<[() => void]> | undefined;
  }
  /**
   * Dentro de uma parte da consulta (`NaFolha`), a mesma peça mora na página, sem janela por cima. O que ela abrir
   * daí em diante volta a ser pop-out.
   */
  const naFolha = getContext<boolean | undefined>('na-folha') === true;
  setContext('na-folha', false);
  const { titulo, sub = '', de, tipo = 'lado', largura = 380, limpo = false, capa, onfecha, children, pe }: Props = $props();

  let dlg = $state() as HTMLDialogElement;
  let carta = $state() as HTMLDivElement;
  let quadro = $state<HTMLDivElement>();
  let miolo = $state<HTMLDivElement>();
  /**
   * O que a pessoa veio fazer vale mais que a foto: conteúdo comprido faz dela uma faixa (1) e, se nem assim couber, uma
   * tira (2). Nunca some: a mesma janela não pode ter capa num dia e não ter no outro. Só encolhe enquanto a janela está aberta, para nada pular de volta.
   */
  let aperto = $state(0);
  let saindo = $state(false);
  let t: ReturnType<typeof setTimeout>;
  let pos = $state<{ x: number; y: number } | null>(null);
  const id = $props.id();

  const folha = (): boolean => innerWidth <= 760;
  function arruma(): void {
    if (naFolha) return;
    if (quadro && miolo) {
      const resto = carta.offsetHeight - quadro.offsetHeight + miolo.scrollHeight - miolo.clientHeight;
      aperto = Math.max(aperto, resto + 84 > innerHeight - 24 ? 2 : resto + 156 > innerHeight * 0.86 ? 1 : 0);
    }
    if (!folha() && tipo === 'lado' && de) pos = aoLado(de, { w: carta.offsetWidth, h: carta.offsetHeight }, { w: innerWidth, h: innerHeight });
    else pos = null;
  }
  onMount(() => {
    if (naFolha) return;
    dlg.showModal();
    arruma();
    const r = carta.getBoundingClientRect();
    const cx = de ? de.x + de.w / 2 : innerWidth / 2;
    const cy = de ? de.y + de.h / 2 : innerHeight / 2;
    // A escala nasce do ponto tocado, não do meio da carta.
    dlg.style.setProperty('--ox', `${Math.max(-80, Math.min(r.width + 80, cx - r.x))}px`);
    dlg.style.setProperty('--oy', `${Math.max(-80, Math.min(r.height + 80, cy - r.y))}px`);
    dlg.style.setProperty('--gx', `${cx}px`);
    dlg.style.setProperty('--gy', `${cy}px`);
    void tick().then(() => {
      const alvo = carta.querySelector<HTMLElement>('[data-foco]');
      (alvo ?? carta).focus({ preventScroll: true });
    });
    // Conteúdo que chega depois da rede muda a altura: a carta volta para dentro da janela.
    const olho = new ResizeObserver(arruma);
    olho.observe(carta);
    // Recusa escrita fora da vista faz o botão parecer quebrado: ela vem para onde a pessoa está olhando.
    const grita = new MutationObserver((l) => {
      const novo = l.flatMap((m) => (m.type === 'characterData' ? [m.target.parentElement] : [...m.addedNodes])).find((n): n is HTMLElement => n instanceof HTMLElement && Boolean(n.closest('[role="alert"]') ?? n.querySelector('[role="alert"]')));
      const alvo = novo?.closest('[role="alert"]') ?? novo?.querySelector('[role="alert"]');
      if (alvo?.textContent?.trim()) alvo.scrollIntoView({ block: 'nearest' });
    });
    if (miolo) grita.observe(miolo, { childList: true, subtree: true, characterData: true });
    return () => {
      grita.disconnect();
      olho.disconnect();
      clearTimeout(t);
      // O botão daqui levou para outra tela, e a janela sumiu antes de fechar.
      setTimeout(recolhe);
    };
  });

  /**
   * Texto escrito aqui e ainda não guardado. Esc, clique fora e X param nele uma vez, para um toque torto não jogar fora o
   * que se escreveu. Campo que se guarda sozinho leva `data-guardado`. Os botões da própria janela fecham direto.
   */
  const antes = new Map<HTMLTextAreaElement, string>();
  let escrito = $state.raw<HTMLTextAreaElement>();
  function lembra(e: FocusEvent): void {
    const c = e.target;
    if (c instanceof HTMLTextAreaElement && !c.readOnly && !antes.has(c)) antes.set(c, c.value);
  }
  function larga(): void {
    if (escrito) return continua();
    const c = [...antes].find(([c, v]) => c.isConnected && !('guardado' in c.dataset) && c.value !== v && c.value.trim().length >= 15)?.[0];
    if (c) escrito = c;
    else fecha();
  }
  function continua(): void {
    const c = escrito;
    escrito = undefined;
    c?.focus();
  }

  function recolhe(): void {
    if (document.activeElement !== document.body) return;
    const embaixo = [...document.querySelectorAll<HTMLElement>('dialog[open] .carta-pop')].at(-1);
    (embaixo ?? document.getElementById('tela'))?.focus({ preventScroll: true });
  }
  export function fecha(): void {
    if (naFolha) return onfecha();
    if (saindo) return;
    saindo = true;
    t = setTimeout(() => {
      dlg?.close();
      onfecha();
      // O navegador devolve o foco a quem abriu. Se essa pessoa mudou de tela ou o botão sumiu, ele cai na tela, não no vazio.
      void tick().then(recolhe);
    }, 140);
  }
</script>

<svelte:window onresize={arruma} />
{#if naFolha}
  <section class="na-folha" aria-labelledby={id}>
    <h2 class="so-leitor" {id}>{titulo}</h2>
    {@render children(fecha)}
    {#if pe}<div class="linha pe">{@render pe(fecha)}</div>{/if}
  </section>
{:else}
<!-- svelte-ignore a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
<dialog
  bind:this={dlg}
  class={[tipo, { saindo, solto: tipo === 'lado' }]}
  aria-labelledby={id}
  oncancel={(e) => {
    if (e.target !== dlg) return;
    e.preventDefault();
    larga();
  }}
  onpointerdown={(e) => e.target === dlg && !escrito && larga()}
  onfocusin={lembra}
>
  {#if de}<span class="gota" aria-hidden="true"></span>{/if}
  <!-- Fechando, ela ainda está à vista por um instante, e não aceita mais toque: o segundo clique faria tudo de novo. -->
  <div bind:this={carta} class="carta-pop" tabindex="-1" inert={saindo} style:--largura="{largura}px" style:left={pos ? `${pos.x}px` : null} style:top={pos ? `${pos.y}px` : null}>
    {#if capa}<div bind:this={quadro} class={['foto', { faixa: aperto === 1, tira: aperto === 2 }]}>{#await import('./capas/Capa.svelte') then { default: Foto }}<Foto nome={capa} />{:catch}{''}{/await}</div>{/if}
    <header class={{ 'so-leitor': limpo, 'com-foto': capa }}>
      <div class="cresce">
        <h2 {id}>{titulo}</h2>
        {#if sub}<p class="apoio">{sub}</p>{/if}
      </div>
      {#if !limpo}<button type="button" class="bt solto so" aria-label="Fechar" onclick={() => (escrito ? fecha() : larga())}><Icone nome="x" /></button>{/if}
    </header>
    <div bind:this={miolo} class="miolo">{@render children(fecha)}</div>
    {#if escrito}
      <div class="perde surge" role="alertdialog" aria-label="Texto sem guardar">
        <p>O que você escreveu ainda não foi guardado.</p>
        <button type="button" class="bt solto" onclick={fecha}>Fechar assim mesmo</button>
        <button type="button" class="bt" onclick={continua} {@attach (n) => n.focus()}>Continuar escrevendo</button>
      </div>
    {:else if pe}<footer>{@render pe(fecha)}</footer>{/if}
  </div>
</dialog>
{/if}

<style>
  .na-folha {
    min-width: 0;
  }
  .pe {
    justify-content: flex-end;
    margin-top: 14px;
  }
  .perde {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 16px;
    border-top: 1px solid var(--linha);
    border-radius: 0 0 20px 20px;
    background: var(--atencao-suave);
  }
  .perde p {
    flex: 1 1 200px;
    font-weight: 550;
  }
  dialog {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    /* Recorta sem rolar: o foco que entra no meio do movimento empurraria a folha para fora da tela. */
    overflow: clip;
  }
  dialog::backdrop {
    background: var(--veu, rgb(20 20 22 / 0.32));
    backdrop-filter: blur(5px);
    animation: surge 220ms ease-out;
  }
  dialog.solto::backdrop {
    background: rgb(20 20 22 / 0.05);
    backdrop-filter: none;
  }
  /* Na gaveta a lista continua à vista: só recua. */
  dialog.gaveta::backdrop {
    background: rgb(20 20 22 / 0.2);
    backdrop-filter: none;
  }
  .saindo::backdrop {
    opacity: 0;
    transition: opacity 140ms;
  }
  .carta-pop {
    position: absolute;
    display: flex;
    flex-direction: column;
    width: min(var(--largura), calc(100vw - 24px));
    max-height: calc(100dvh - 24px);
    border-radius: 20px;
    background: var(--papel);
    box-shadow: var(--sombra-alta);
    outline: none;
    transform-origin: var(--ox, 50%) var(--oy, 50%);
    animation: abre 460ms var(--curva);
  }
  .centro > .carta-pop,
  .solto > .carta-pop:not([style*='left']) {
    left: 50%;
    top: 50%;
    translate: -50% -50%;
  }
  .gaveta > .carta-pop {
    right: 8px;
    top: 8px;
    min-height: 220px;
    max-height: calc(100dvh - 16px);
    animation: desliza 320ms var(--curva);
  }
  .saindo .carta-pop {
    opacity: 0;
    transform: scale(0.97);
    transition: opacity 140ms, transform 140ms;
  }
  .gota {
    position: absolute;
    left: var(--gx);
    top: var(--gy);
    width: var(--alvo);
    height: var(--alvo);
    margin: -22px 0 0 -22px;
    border-radius: 50% 6px 50% 50%;
    background: var(--ambar);
    opacity: 0;
    pointer-events: none;
    animation: gota 420ms var(--curva);
  }
  header {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 13px 11px 3px 20px;
  }
  /* A primeira linha do título fica na altura do X, no mouse e no dedo. */
  header > div {
    padding-top: calc((var(--alvo) - 24px) / 2);
  }
  .miolo {
    flex: 1;
    min-height: 0;
    padding: 13px 20px 20px;
    overflow: auto;
    overscroll-behavior: contain;
  }
  footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 20px 16px;
    border-top: 1px solid var(--linha);
  }
  h2 {
    font-size: 17px;
    letter-spacing: -0.015em;
  }
  /* A foto fica emoldurada no papel, e o X vira vidro em cima dela. */
  .foto {
    flex: none;
    height: 156px;
    margin: 7px 7px 0;
    border-radius: 14px;
    background: var(--bandeja);
    overflow: hidden;
  }
  .faixa {
    height: 84px;
  }
  .tira {
    height: 60px;
  }
  .com-foto {
    padding: 15px 20px 2px;
  }
  .com-foto > div {
    padding-top: 0;
  }
  .com-foto h2 {
    font-size: 21px;
    line-height: 1.25;
    letter-spacing: -0.025em;
  }
  .com-foto > .bt {
    position: absolute;
    top: 15px;
    right: 15px;
    border-radius: 50%;
    background: rgb(20 20 22 / 0.34);
    backdrop-filter: blur(10px) saturate(1.3);
    color: var(--sobre-foto);
  }
  .com-foto > .bt:hover {
    background: rgb(20 20 22 / 0.52);
  }
  /* Tela baixa: o que a pessoa veio fazer vale mais que a foto. */
  @media (max-height: 700px) {
    .foto {
      height: 84px;
    }
  }
  @media (max-height: 520px) {
    .foto {
      height: 52px;
    }
  }
  @keyframes abre {
    from {
      opacity: 0;
      transform: scale(0.24);
    }
    45% {
      opacity: 1;
    }
  }
  @keyframes gota {
    from {
      opacity: 1;
      transform: rotate(-42deg) scale(0.3);
    }
    40% {
      opacity: 1;
      transform: rotate(-42deg) scale(1);
    }
    to {
      opacity: 0;
      transform: rotate(-42deg) scale(1.6);
    }
  }
  @keyframes desliza {
    from {
      opacity: 0;
      transform: translateX(48px);
    }
  }
  @media (max-width: 760px) {
    .carta-pop {
      left: 0 !important;
      right: 0;
      top: auto !important;
      bottom: 0;
      width: 100%;
      max-height: 90dvh;
      translate: none !important;
      border-radius: 20px 20px 0 0;
      animation-name: sobe-folha;
      animation-duration: 320ms;
    }
    .gaveta > .carta-pop {
      right: 0;
      bottom: 0;
      max-height: 90dvh;
      animation-name: sobe-folha;
    }
    .saindo .carta-pop {
      transform: translateY(24px);
    }
    .gota {
      display: none;
    }
  }
  @keyframes sobe-folha {
    from {
      transform: translateY(100%);
    }
  }
  /* No bolso pequeno, o recado do pé fica em cima do botão, na largura toda. */
  @media (max-width: 360px) {
    footer {
      flex-wrap: wrap;
    }
    footer > :global(:is(.miudo, .erro).cresce:not(:empty)) {
      flex-basis: 100%;
    }
  }
</style>
