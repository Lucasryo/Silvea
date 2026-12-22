<script lang="ts" generics="T extends string">
  /** As partes de uma mesma coisa. O traço anda até a aba escolhida; `ponto` avisa que há algo vivo ali. */
  interface Props { nome: string; opcoes: { v: T; t: string; n?: number | string | undefined; ponto?: boolean }[]; valor: T; onmuda: (v: T) => void; naFaixa?: boolean }
  const { nome, opcoes, valor, onmuda, naFaixa = false }: Props = $props();
  let caixa: HTMLDivElement;
  let traco = $state<{ x: number; w: number } | null>(null);
  const botoes = (): NodeListOf<HTMLElement> => caixa.querySelectorAll<HTMLElement>('[role=tab]');
  function mede(): void {
    const b = botoes()[opcoes.findIndex((o) => o.v === valor)];
    // No celular as abas rolam: a escolhida nunca fica fora da vista.
    if (b && caixa.scrollWidth > caixa.clientWidth) caixa.scrollLeft = b.offsetLeft - (caixa.clientWidth - b.offsetWidth) / 2;
    traco = b ? { x: b.offsetLeft + 8, w: b.offsetWidth - 16 } : null;
  }
  $effect(() => {
    void [valor, opcoes];
    mede();
  });
  function anda(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const i = (opcoes.findIndex((o) => o.v === valor) + d + opcoes.length) % opcoes.length;
    onmuda(opcoes[i]!.v);
    botoes()[i]?.focus();
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div bind:this={caixa} class={['abas', { naFaixa }]} role="tablist" aria-label={nome} onkeydown={anda} {@attach (n) => { const o = new ResizeObserver(mede); o.observe(n); return () => o.disconnect(); }}>
  {#each opcoes as o (o.v)}
    <button type="button" role="tab" aria-selected={o.v === valor} tabindex={o.v === valor ? 0 : -1} onclick={() => onmuda(o.v)}>{o.t}{#if o.n !== undefined}<b>{o.n}</b>{/if}{#if o.ponto}<i class="ponto"><span class="so-leitor">tem novidade</span></i>{/if}</button>
  {/each}
  {#if traco}<i class="traco" style:width="{traco.w}px" style:transform="translateX({traco.x}px)"></i>{/if}
</div>

<style>
  .abas {
    margin-left: -11px;
    border: 0;
  }
  .naFaixa {
    align-self: stretch;
  }
  .naFaixa button {
    min-height: 54px;
  }
  .abas button::after {
    display: none;
  }
  b {
    min-width: 19px;
    padding: 0 5px;
    border-radius: 6px;
    background: var(--bandeja);
    color: var(--tinta-2);
    font-size: 11.5px;
    font-weight: 600;
    line-height: 18px;
    text-align: center;
  }
  [aria-selected='true'] b {
    background: var(--suave);
    color: var(--cor);
  }
  .abas .traco {
    position: absolute;
    left: 0;
    bottom: 0;
    height: 2px;
    min-height: 0;
    padding: 0;
    border-radius: 2px;
    background: var(--cor);
    transition: transform 280ms var(--curva), width 280ms var(--curva);
  }
  .abas {
    position: relative;
  }
  .ponto {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ambar);
  }
  @media (max-width: 900px) {
    .naFaixa button {
      min-height: 44px;
    }
  }
</style>
