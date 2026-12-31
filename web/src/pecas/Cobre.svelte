<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { coberta } from '../nucleo/coberta.svelte';

  /**
   * Cobre tudo sem desmontar nada: o que estava aberto e escrito continua embaixo, fora da vista, do leitor de tela
   * e da impressão, e nenhum atalho chega lá. Quem descobre é o que vai dentro.
   */
  const { rotulo, children }: { rotulo: string; children: Snippet } = $props();
  let janela: HTMLDialogElement;
  const campo = (): HTMLElement | null => janela.querySelector('input:not([type=checkbox], [readonly]), button');
  onMount(() => {
    const antes = document.activeElement as HTMLElement | null;
    document.documentElement.classList.add('travada');
    coberta.agora = true;
    janela.showModal();
    campo()?.focus();
    // Atalho de tela não corre embaixo da trava, e janela que abrir depois não passa por cima dela.
    const tecla = (e: KeyboardEvent): void => {
      if (e.key === 'Escape') e.preventDefault();
      if (!janela.contains(e.target as Node)) {
        e.stopImmediatePropagation();
        if (e.key !== 'Tab') e.preventDefault();
      }
    };
    const olho = new MutationObserver((l) => {
      if (!l.some((m) => m.target !== janela && (m.target as HTMLDialogElement).open)) return;
      const f = document.activeElement as HTMLElement | null;
      janela.close();
      janela.showModal();
      if (f && janela.contains(f)) f.focus();
      else campo()?.focus();
    });
    addEventListener('keydown', tecla, true);
    olho.observe(document.body, { subtree: true, attributes: true, attributeFilter: ['open'] });
    return () => {
      removeEventListener('keydown', tecla, true);
      olho.disconnect();
      coberta.agora = false;
      document.documentElement.classList.remove('travada');
      janela.close();
      if (antes?.isConnected) antes.focus({ preventScroll: true });
    };
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog bind:this={janela} class="trava" aria-label={rotulo} oncancel={(e) => e.preventDefault()}>{@render children()}</dialog>

<style>
  /* Visibilidade, e não sumiço: cada tela guarda a rolagem, o texto e a seleção como estavam. */
  :global(html.travada body *:not(.trava, .trava *)) {
    visibility: hidden !important;
  }
  .trava {
    display: grid;
    grid-template-rows: auto 1fr;
    width: 100vw;
    max-width: none;
    height: 100dvh;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: var(--papel);
    color: var(--tinta);
  }
</style>
