<script lang="ts">
  import { onMount } from 'svelte';
  import Gota from '../pecas/Gota.svelte';
  import { rota } from '../nucleo/rota.svelte';

  /**
   * A mão da Silvea. A tela já abre com os valores; aqui a gota passa de campo em campo e descobre cada um, para a
   * pessoa ver o que foi posto e de que jeito. Para no passo que é dela. Qualquer toque, tecla ou rolagem termina na
   * hora, e nada fica pela metade porque nada dependia da mão.
   */
  const { diz, onfim }: { diz: string; onfim: () => void } = $props();
  const TUDO = 1000;
  const raiz = document.documentElement;
  const calmo = matchMedia('(prefers-reduced-motion: reduce)').matches;
  let alvo = $state.raw<{ x: number; y: number } | null>(null);
  let fala = $state(false);
  let gota = $state<HTMLElement>();
  let acabou = false;
  const campos = (): HTMLElement[] => [...document.querySelectorAll<HTMLElement>('[data-mao]')].filter((x) => x.offsetParent !== null || x.getClientRects().length);
  const espera = (ms: number): Promise<void> => new Promise((r) => setTimeout(r, ms));

  function poe(x: Element, beira = 0): void {
    const r = x.getBoundingClientRect();
    alvo = { x: Math.max(4, Math.min(innerWidth - 30, r.left - 11 + beira)), y: Math.max(4, Math.min(innerHeight - 34, r.top + Math.min(r.height / 2, 34) - 12)) };
    // Sobe de novo por cima da janela que acabou de abrir.
    if (gota && !gota.matches(':popover-open')) gota.showPopover();
  }
  const mostra = (x: HTMLElement): void => x.classList.add('mao-ja');
  function para(): void {
    if (acabou) return;
    acabou = true;
    for (const x of campos()) mostra(x);
    raiz.classList.remove('a-mao');
    const dela = document.querySelector<HTMLElement>('[data-mao-falta]') ?? document.querySelector<HTMLElement>('[data-mao-fim]');
    if (dela) {
      dela.scrollIntoView({ block: 'nearest', behavior: calmo ? 'auto' : 'smooth' });
      dela.focus({ preventScroll: true });
      dela.classList.add('mao-dela');
      requestAnimationFrame(() => poe(dela));
      // A gaveta ainda pode estar chegando: assenta de novo quando ela parar.
      setTimeout(() => dela.isConnected && poe(dela), 340);
    }
    fala = Boolean(dela);
    setTimeout(() => {
      for (const x of document.querySelectorAll('.mao-ja, .mao-dela')) x.classList.remove('mao-ja', 'mao-dela');
      onfim();
    }, dela ? 2800 : 900);
  }
  /** O primeiro toque só interrompe: não pode cair, sem querer, em cima de Receber ou de Assinar. */
  function toca(e: Event): void {
    if (!e.isTrusted || acabou) return;
    if (e instanceof KeyboardEvent && (e.repeat || ['Shift', 'Control', 'Alt', 'Meta'].includes(e.key))) return;
    if (e instanceof KeyboardEvent && (e.key === 'Enter' || e.key === ' ')) e.preventDefault();
    if (!campos().length) return;
    para();
    if (e.type !== 'pointerdown') return;
    const segura = (c: Event): void => {
      if (!(c.target as Element).closest('[data-mao-fim]')) return;
      c.preventDefault();
      c.stopPropagation();
    };
    addEventListener('click', segura, { capture: true, once: true });
    setTimeout(() => removeEventListener('click', segura, { capture: true }), 700);
  }
  onMount(() => {
    const EV = ['pointerdown', 'keydown', 'wheel'] as const;
    for (const n of EV) addEventListener(n, toca, { capture: true });
    const onde = rota.caminho;
    void (async () => {
      const t0 = performance.now();
      let n = 0;
      // A tela pode vir do servidor: espera os campos chegarem e pararem de chegar.
      while (!acabou && performance.now() - t0 < 4000) {
        const k = campos().length;
        if (k && k === n && document.querySelector('[data-mao-fim], [data-mao-falta]')) break;
        n = k;
        await espera(90);
      }
      const l = campos();
      if (!l.length || calmo) return para();
      const passo = Math.min(210, TUDO / (l.length + 1));
      for (const x of l) {
        if (acabou) return;
        x.scrollIntoView({ block: 'nearest' });
        poe(x);
        await espera(passo * 0.55);
        mostra(x);
        await espera(passo * 0.45);
      }
      para();
    })();
    // Saiu da tela no meio: a mão não segue ninguém.
    const vigia = setInterval(() => rota.caminho.split('/')[1] !== onde.split('/')[1] && !campos().length && acabou && onfim(), 400);
    return () => {
      acabou = true;
      clearInterval(vigia);
      raiz.classList.remove('a-mao');
      for (const n of EV) removeEventListener(n, toca, { capture: true });
    };
  });
</script>

<div bind:this={gota} popover="manual" class={['mao sem-papel', { fala }]} style:transform={alvo ? `translate(${alvo.x}px, ${alvo.y}px)` : 'translate(50vw, 40vh)'} aria-hidden="true"><Gota t={24} /></div>
<p class="so-leitor" role="status">{fala ? `Preenchido com o que você pediu. ${diz}` : ''}</p>

<style>
  .mao {
    position: fixed;
    inset: 0 auto auto 0;
    margin: 0;
    padding: 0;
    border: 0;
    overflow: visible;
    background: none;
    pointer-events: none;
    filter: drop-shadow(0 6px 10px rgb(29 22 8 / 0.28));
    transition: transform 0.12s var(--curva);
  }
  .mao.fala {
    animation: assenta 2.7s var(--curva) both;
  }
  @keyframes assenta {
    70% { opacity: 1; }
    100% { opacity: 0; }
  }
  :global(html.a-mao [data-mao]:not(.mao-ja)) {
    clip-path: inset(-4px 100% -4px -4px);
  }
  :global([data-mao].mao-ja) {
    animation: descobre 0.24s var(--curva), brilha 1.5s var(--curva);
  }
  :global(div[data-mao].mao-ja) {
    border-radius: var(--r);
  }
  :global(.mao-dela) {
    animation: chama 1.1s var(--curva) 2;
  }
  @keyframes -global-descobre {
    from { clip-path: inset(-4px 100% -4px -4px); }
    to { clip-path: inset(-4px); }
  }
  @keyframes -global-brilha {
    0%, 50% { box-shadow: 0 0 0 3px color-mix(in srgb, var(--cor) 42%, transparent); }
    100% { box-shadow: 0 0 0 3px transparent; }
  }
  @keyframes -global-chama {
    50% { box-shadow: 0 0 0 5px color-mix(in srgb, var(--cor) 45%, transparent); }
  }
  @media (prefers-reduced-motion: reduce) {
    .mao { display: none; }
    :global([data-mao].mao-ja),
    :global(.mao-dela) { animation: none; box-shadow: 0 0 0 3px color-mix(in srgb, var(--cor) 45%, transparent); }
  }
</style>
