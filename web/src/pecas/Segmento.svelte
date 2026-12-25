<script lang="ts" generics="T extends string">
  interface Props {
    nome: string;
    opcoes: { v: T; t: string }[];
    valor: T;
    onmuda: (v: T) => void;
    cheio?: boolean;
  }
  const { nome, opcoes, valor, onmuda, cheio = false }: Props = $props();
  let caixa: HTMLDivElement;
  function anda(e: KeyboardEvent): void {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const i = (opcoes.findIndex((o) => o.v === valor) + d + opcoes.length) % opcoes.length;
    onmuda(opcoes[i]!.v);
    caixa.querySelectorAll<HTMLElement>('button')[i]?.focus();
  }
</script>

<!-- svelte-ignore a11y_interactive_supports_focus -->
<div bind:this={caixa} class={['seg', { cheio }]} role="radiogroup" aria-label={nome} onkeydown={anda}>
  {#each opcoes as o (o.v)}
    <button type="button" role="radio" aria-checked={o.v === valor} tabindex={o.v === valor ? 0 : -1} onclick={() => onmuda(o.v)}>{o.t}</button>
  {/each}
</div>

<style>
  .seg {
    display: inline-flex;
    padding: 2px;
    border-radius: var(--r);
    background: var(--bandeja);
  }
  .cheio {
    display: flex;
  }
  button {
    /* Cada opção parte do tamanho do próprio nome: dividir por igual jogava o nome comprido para fora. */
    flex: 1 1 auto;
    min-width: var(--alvo);
    min-height: calc(var(--alvo) - 4px);
    /* A área de toque passa da borda para dar os 44 pontos. */
    position: relative;
    padding: 0 13px;
    border-radius: 7px;
    border: 1px solid transparent;
    color: var(--tinta-2);
    font-size: 13px;
    font-weight: 550;
    text-align: center;
    white-space: nowrap;
    transition: background-color 180ms, color 180ms;
  }
  @media (max-width: 430px) {
    button {
      padding: 0 8px;
    }
  }
  button::after {
    content: '';
    position: absolute;
    inset: -3px 0;
  }
  [aria-checked='true'] {
    background: var(--papel);
    border-color: var(--linha);
    box-shadow: var(--sombra-p);
    color: var(--tinta);
  }
</style>
