<script lang="ts">
  import { getContext, onMount, setContext, tick, type Snippet } from 'svelte';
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
  const { titulo, sub = '', de, tipo = 'lado', largura = 380, limpo = false, onfecha, children, pe }: Props = $props();

  let dlg = $state() as HTMLDialogElement;
  let carta = $state() as HTMLDivElement;
  let saindo = $state(false);
  let t: ReturnType<typeof setTimeout>;
  let pos = $state<{ x: number; y: number } | null>(null);
  const id = $props.id();

  const folha = (): boolean => innerWidth <= 760;
  function arruma(): void {
    if (naFolha) return;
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
    return () => {
      olho.disconnect();
      clearTimeout(t);
      // O botão daqui levou para outra tela, e a janela sumiu antes de fechar.
      setTimeout(recolhe);
    };
  });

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
    fecha();
  }}
  onpointerdown={(e) => e.target === dlg && fecha()}
>
  {#if de}<span class="gota" aria-hidden="true"></span>{/if}
  <div bind:this={carta} class="carta-pop" tabindex="-1" style:--largura="{largura}px" style:left={pos ? `${pos.x}px` : null} style:top={pos ? `${pos.y}px` : null}>
    <header class={{ 'so-leitor': limpo }}>
      <div class="cresce">
        <h2 {id}>{titulo}</h2>
        {#if sub}<p class="apoio">{sub}</p>{/if}
      </div>
      {#if !limpo}<button class="bt solto so" aria-label="Fechar" onclick={fecha}><Icone nome="x" /></button>{/if}
    </header>
    <div class="miolo">{@render children(fecha)}</div>
    {#if pe}<footer>{@render pe(fecha)}</footer>{/if}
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
    border-radius: var(--r-g);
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
    bottom: 8px;
    max-height: none;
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
    padding: 11px 9px 9px 18px;
    border-bottom: 1px solid var(--linha);
  }
  /* A primeira linha do título fica na altura do X, no mouse e no dedo. */
  header > div {
    padding-top: calc((var(--alvo) - 24px) / 2);
  }
  .miolo {
    flex: 1;
    min-height: 0;
    padding: 16px 18px 18px;
    overflow: auto;
    overscroll-behavior: contain;
  }
  footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 18px;
    border-top: 1px solid var(--linha);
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
      border-radius: var(--r-g) var(--r-g) 0 0;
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
