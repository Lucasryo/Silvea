<script lang="ts">
  import { onMount, tick, type Snippet } from 'svelte';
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
    pe?: Snippet<[() => void]>;
  }
  const { titulo, sub = '', de, tipo = 'lado', largura = 380, limpo = false, onfecha, children, pe }: Props = $props();

  let dlg: HTMLDialogElement;
  let carta: HTMLDivElement;
  let saindo = $state(false);
  let t: ReturnType<typeof setTimeout>;
  let pos = $state<{ x: number; y: number } | null>(null);
  const id = $props.id();

  const folha = (): boolean => innerWidth <= 760;
  function arruma(): void {
    if (!folha() && tipo === 'lado' && de) pos = aoLado(de, { w: carta.offsetWidth, h: carta.offsetHeight }, { w: innerWidth, h: innerHeight });
    else pos = null;
  }
  onMount(() => {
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
    };
  });

  export function fecha(): void {
    if (saindo) return;
    saindo = true;
    t = setTimeout(() => {
      dlg?.close();
      onfecha();
    }, 140);
  }
</script>

<svelte:window onresize={arruma} />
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

<style>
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
    overflow: hidden;
  }
  dialog::backdrop {
    background: rgb(27 23 18 / 0.28);
    animation: surge 220ms ease-out;
  }
  dialog.solto::backdrop {
    background: rgb(27 23 18 / 0.06);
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
    background: #fff;
    box-shadow: var(--sombra-alta);
    outline: none;
    transform-origin: var(--ox, 50%) var(--oy, 50%);
    animation: abre 460ms var(--curva);
  }
  .centro .carta-pop,
  .solto .carta-pop:not([style*='left']) {
    left: 50%;
    top: 50%;
    translate: -50% -50%;
  }
  .gaveta .carta-pop {
    right: 12px;
    top: 12px;
    bottom: 12px;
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
    width: 44px;
    height: 44px;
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
    padding: 18px 12px 4px 22px;
  }
  header > div {
    padding-top: 6px;
  }
  .miolo {
    flex: 1;
    min-height: 0;
    padding: 10px 22px 22px;
    overflow: auto;
    overscroll-behavior: contain;
  }
  footer {
    display: flex;
    gap: 10px;
    padding: 14px 22px 20px;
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
      border-radius: 20px 20px 0 0;
      animation-name: sobe-folha;
      animation-duration: 320ms;
    }
    .gaveta .carta-pop {
      right: 0;
      bottom: 0;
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
</style>
